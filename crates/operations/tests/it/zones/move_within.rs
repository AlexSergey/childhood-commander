//! A move within one storage of a phone, which moves the item itself: what is asked, what each answer to a conflict
//! sends, and what each stop leaves and says. What a phone calls done and did not do is in `doubt.rs`, every call of
//! every way that fails in `sweep.rs`.

mod doubt;
mod sweep;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};

use commander_core::{
    AnswerKey, CancelToken, CoreKey, FieldValue, LineKind, OPERATION_REFUSED_INTO_ITSELF, OPERATION_ZONE_GONE,
    Operation, OperationError, OperationReport, Placing, Question, QuestionBody, QuestionId, REPORT_DELETED_FIRST,
    REPORT_FAILED_CHANGED, REPORT_FAILED_EXISTS, REPORT_FAILED_STILL_LISTED, REPORT_FAILED_VERIFY,
    REPORT_KEPT_NEW_ITEMS, REPORT_KEPT_ONE_FOLDER, REPORT_KEPT_RENAMED, REPORT_KEPT_REPLACED, REPORT_LEFT_REPLACING,
    REPORT_ONE_FILE_TAKEN, REPORT_ONE_OF_TWO, REPORT_SKIPPED_ANSWERED, REPORT_SKIPPED_CHANGED,
    REPORT_SKIPPED_KIND_DIFFERS, REPORT_SKIPPED_NOT_ITS_NAME, REPORT_SKIPPED_NOT_ITS_NAME_FOLDER,
    REPORT_SKIPPED_ONE_FILE, REPORT_SKIPPED_ONE_FOLDER, REPORT_SKIPPED_TWIN, ReportLine, Text, TextArg, ZoneError,
    ZoneFiles, conflicts_note, core_text, keep_both_no_dates_note, one_file_note, zone_note,
};
use commander_testing::{
    LeftBehind, LeftoverActs, MemoryNode, MemoryZoneFiles, ScriptedQuestions, ScriptedReply, ZoneCall, ZoneCallKind,
    remove_item, rename_item,
};

use super::copy_within::{undated, within};
use super::doubled_folder::refusal;
use super::support::{PHONE_NAME, copy_of, dated, failed, failed_with, file, kept, move_of, on_phone, sides};
use super::to_phone::{answers, bytes_at, for_all, odd, removed, rename};
use crate::copying::{cancelled, key, line};
use crate::support::{Ran, confirm};

/// The item that is moved, the folder it goes to and its name there.
pub(super) const S: &str = "/A/a.jpg";
pub(super) const B: &str = "/B";
pub(super) const T: &str = "/B/a.jpg";
/// Where an old item of the first run is put: hidden, and a visible name.
pub(super) const OLD: &str = "/B/.a.jpg.ccold-1-1";
pub(super) const VISIBLE: &str = "/B/a (2).jpg";
/// The number that `S` gets in its own folder.
const NUMBERED: &str = "/A/a (2).jpg";

pub(super) const NEW: &[u8] = b"new";
pub(super) const OLDER: &[u8] = b"an old one";

/// A phone that moves its items itself, and renames them or cannot: `S`, and the empty folder `B`.
pub(super) fn phone(renames: bool) -> MemoryZoneFiles {
    empty(renames).with_node(S, file(NEW))
}

pub(super) fn empty(renames: bool) -> MemoryZoneFiles {
    let zone = MemoryZoneFiles::new(&[]).with_node("/A", MemoryNode::Folder).with_node(B, MemoryNode::Folder);
    zone.with_facts(|facts| {
        facts.device = Some("one".to_owned());
        facts.moves = true;
        facts.placing = if renames { Placing::Rename } else { Placing::Direct };
    })
}

/// `phone` with an old file at `T`.
pub(super) fn over(renames: bool) -> MemoryZoneFiles {
    phone(renames).with_node(T, file(OLDER))
}

pub(super) fn changing(
    kind: ZoneCallKind,
    nth: usize,
    build: MemoryZoneFiles,
    act: fn(&MemoryZoneFiles),
) -> Arc<MemoryZoneFiles> {
    Arc::new_cyclic(|zone: &Weak<MemoryZoneFiles>| {
        let zone = Weak::clone(zone);
        build.watching(kind, nth, move || act(&zone.upgrade().unwrap()))
    })
}

/// `items` moved into `B` of `zone`, the transfer confirmed, then `replies`.
#[track_caller]
fn moved(zone: &Arc<MemoryZoneFiles>, items: &[&str], replies: Vec<ScriptedReply>) -> (Ran, Vec<Question>) {
    moved_by(zone, items, &answers(replies))
}

#[track_caller]
fn moved_by(zone: &Arc<MemoryZoneFiles>, items: &[&str], questions: &ScriptedQuestions) -> (Ran, Vec<Question>) {
    let sides = sides(&[], Arc::clone(zone));
    let items = items.iter().map(|item| on_phone(item)).collect();
    let ran = sides.run(&move_of(items, on_phone(B)), questions);
    assert_eq!(questions.refused(), []);
    (ran, questions.questions())
}

/// The report of `S` moved, and every reply taken.
#[track_caller]
fn report(zone: &Arc<MemoryZoneFiles>, replies: Vec<ScriptedReply>) -> OperationReport {
    let wanted = replies.len() + 1;
    let (ran, asked) = moved(zone, &[S], replies);
    assert_eq!(asked.len(), wanted, "{:?}", ran.result);
    zone.assert_kept();
    ran.result.unwrap()
}

/// The answers of a Replace: where the phone cannot rename the old one is deleted first, by its own answer.
pub(super) fn replace(renames: bool) -> Vec<ScriptedReply> {
    if renames { vec![key(AnswerKey::Replace)] } else { vec![key(AnswerKey::Replace), key(AnswerKey::Replace)] }
}

pub(super) fn move_to(from: &str, to: &str) -> ZoneCall {
    ZoneCall::MoveTo { from: from.into(), to: to.into() }
}

#[track_caller]
pub(super) fn holds(zone: &MemoryZoneFiles, path: &str, bytes: &[u8]) {
    assert_eq!(bytes_at(zone, path).as_deref(), Some(bytes), "{path}: {:?}", zone.files());
}

/// `S` was not moved and not counted: it is where it was.
#[track_caller]
pub(super) fn stays(zone: &MemoryZoneFiles, report: &OperationReport) {
    assert_eq!((report.items_done, &report.done), (0, &Vec::new()), "{report:?}");
    holds(zone, S, NEW);
}

pub(super) fn changed(item: &str) -> ReportLine {
    line(LineKind::Failed, REPORT_FAILED_CHANGED, item)
}

/// The line of `item`, which may be at one of two places.
pub(super) fn either(item: &str, one: &str, other: &str) -> ReportLine {
    let text = core_text(REPORT_ONE_OF_TWO)
        .with("name", TextArg::Text(item.to_owned()))
        .with("zone", TextArg::Text(PHONE_NAME.to_owned()))
        .with("one", TextArg::Path(one.to_owned()))
        .with("other", TextArg::Path(other.to_owned()));
    ReportLine { kind: LineKind::Failed, text }
}

pub(super) fn of_the_phone(kind: LineKind, key: CoreKey, item: &str) -> ReportLine {
    let mut line = line(kind, key, item);
    line.text = line.text.with("zone", TextArg::Text(PHONE_NAME.to_owned()));
    line
}

pub(super) fn beside(kind: LineKind, key: CoreKey, item: &str, other: &str) -> ReportLine {
    let mut line = of_the_phone(kind, key, item);
    line.text = line.text.with("other", TextArg::Text(other.to_owned()));
    line
}

/// The old one's, at the visible name `at`.
pub(super) fn shown_at(at: &str) -> ReportLine {
    kept(REPORT_KEPT_REPLACED, "a.jpg", Path::new(at))
}

/// The line of an error that the user was asked about and skipped.
pub(super) fn skipped(error: &ZoneError, item: &str) -> ReportLine {
    ReportLine { kind: LineKind::Skipped, text: error.text(item, PHONE_NAME) }
}

pub(super) fn gone() -> Text {
    core_text(OPERATION_ZONE_GONE)
}

/// What the transfer question notes.
pub(super) fn notes(question: &Question) -> Vec<Text> {
    match question.view(QuestionId::new(1)).body {
        QuestionBody::Transfer { notes, .. } => notes,
        other => unreachable!("{other:?}"),
    }
}

/// How many calls of `kind` came right before the first one that `is_it`.
#[track_caller]
fn before(zone: &MemoryZoneFiles, kind: fn(&ZoneCall) -> bool, is_it: impl Fn(&ZoneCall) -> bool) -> usize {
    let calls = zone.calls();
    let at = calls.iter().position(is_it).unwrap();
    calls[..at].iter().filter(|call| kind(call)).count()
}

fn is_look(call: &ZoneCall) -> bool {
    matches!(call, ZoneCall::Look(_))
}

/// An app takes the entry at `path` away.
pub(super) fn take(zone: &MemoryZoneFiles, path: &str) {
    let there = zone.look(Path::new(path), &CancelToken::new()).unwrap().unwrap();
    remove_item(zone, &there).unwrap();
}

mod negative {
    use super::*;

    /// The move of `items` into `to` ends so before anything is asked.
    #[track_caller]
    fn refused_unasked(zone: MemoryZoneFiles, items: &[&str], to: &str) -> OperationError {
        let sides = sides(&[], zone);
        let questions = ScriptedQuestions::new(Vec::new());
        let items = items.iter().map(|item| on_phone(item)).collect();
        let ended = sides.run(&move_of(items, on_phone(to)), &questions).result.unwrap_err();
        assert_eq!(questions.questions(), []);
        sides.the_phone_is_untouched();
        ended
    }

    fn into_itself(name: &str) -> OperationError {
        let reason = core_text(OPERATION_REFUSED_INTO_ITSELF).with("name", TextArg::Text(name.to_owned()));
        OperationError::Refused { reason }
    }

    #[test]
    fn a_folder_into_itself_is_refused() {
        for renames in [true, false] {
            let zone = || phone(renames).with_node("/A/in/x", file(b"x"));
            assert_eq!(refused_unasked(zone(), &["/A"], "/A"), into_itself("A"));
            assert_eq!(refused_unasked(zone(), &["/A"], "/A/in"), into_itself("A"));
        }
    }

    #[test]
    fn one_file_by_two_paths_is_never_replaced_by_itself() {
        for renames in [true, false] {
            let zone = || phone(renames).with_second_entry("/A", "a");
            for item in [S, "/A"] {
                let reason = refusal("a", "A");
                assert_eq!(refused_unasked(zone(), &[item], "/a"), OperationError::Refused { reason });
            }
        }
    }

    #[test]
    fn an_item_found_under_another_name_than_the_panel_showed_is_skipped_and_not_asked_about() {
        for renames in [true, false] {
            let zone = Arc::new(phone(renames).ignoring_case().with_node("/A/b.jpg", file(b"b")));

            let (ran, asked) = moved(&zone, &["/A/A.JPG", "/A/b.jpg"], Vec::new());

            let report = ran.result.unwrap();
            assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "A.JPG")]);
            assert!(!format!("{asked:?}").contains("A.JPG"), "{asked:?}");
            assert_eq!(zone.acts(), [move_to("/A/b.jpg", "/B/b.jpg")]);
            zone.assert_kept();
        }
    }

    #[test]
    fn a_source_that_changed_since_the_question_is_skipped() {
        let changes: [fn(&MemoryZoneFiles); 2] = [|zone| zone.write_over(S, file(b"another")), |zone| take(zone, S)];
        for change in changes {
            let counted = Arc::new(phone(true));
            moved(&counted, &[S], Vec::new()).0.result.unwrap();
            let looks = before(&counted, is_look, |call| *call == move_to(S, T));
            // The source, then the target, right before the act.
            let zone = changing(ZoneCallKind::Look, looks - 1, phone(true), change);

            let report = report(&zone, Vec::new());

            assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "a.jpg")]);
            assert!(!zone.acts().contains(&move_to(S, T)));
        }
    }

    #[test]
    fn a_source_that_got_another_case_of_its_name_since_is_skipped() {
        let counted = Arc::new(phone(true));
        moved(&counted, &[S], Vec::new()).0.result.unwrap();
        let looks = before(&counted, is_look, |call| *call == move_to(S, T));
        let zone = changing(ZoneCallKind::Look, looks - 1, phone(true).ignoring_case(), |zone| {
            let there = zone.look(Path::new(S), &CancelToken::new()).unwrap().unwrap();
            rename_item(zone, &there, "A.JPG".as_ref()).unwrap();
        });
        let report = report(&zone, Vec::new());
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "a.jpg")]);
        holds(&zone, "/A/A.JPG", NEW);
    }

    #[test]
    fn a_cancel_before_an_item_moves_nothing_more() {
        let token = CancelToken::new();
        let pressed = token.clone();
        // As the first one goes: it is finished.
        let zone = over(true).with_node("/A/b.jpg", file(b"b"));
        let zone = Arc::new(zone.watching(ZoneCallKind::Rename, 1, move || pressed.cancel()));
        let sides = sides(&[], Arc::clone(&zone));
        let move_both = move_of(vec![on_phone(S), on_phone("/A/b.jpg")], on_phone(B));

        let ran = sides.run_with(&token, &move_both, &answers(replace(true)), |_, _| {});

        let report = cancelled(ran.result);
        assert_eq!((report.items_done, report.done, report.lines), (1, vec![PathBuf::from(S)], Vec::new()));
        assert_eq!(zone.acts(), [rename(T, OLD), move_to(S, T), removed(OLD)]);
        holds(&zone, "/A/b.jpg", b"b");
        zone.assert_kept();
    }

    #[test]
    fn a_cancelled_conflict_changes_nothing() {
        for renames in [true, false] {
            let zone = Arc::new(over(renames));
            let (ran, _) = moved(&zone, &[S], vec![key(AnswerKey::Cancel)]);
            stays(&zone, &cancelled(ran.result));
            assert_eq!(zone.acts(), []);
        }
    }

    #[test]
    fn a_refused_move_gives_the_old_one_its_name() {
        let zone = Arc::new(over(true).failing(ZoneCallKind::MoveTo, odd()));

        let report = report(&zone, [replace(true), vec![key(AnswerKey::Skip)]].concat());

        assert_eq!(report.lines, [skipped(&odd(), "a.jpg")]);
        assert_eq!(zone.acts(), [rename(T, OLD), move_to(S, T), rename(OLD, T)]);
        stays(&zone, &report);
        holds(&zone, T, OLDER);
    }

    #[test]
    fn a_refused_move_is_tried_again_only_when_the_user_says_so() {
        let zone = Arc::new(phone(true).failing(ZoneCallKind::MoveTo, odd()));
        let report = report(&zone, vec![key(AnswerKey::Retry)]);
        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert_eq!(zone.acts(), [move_to(S, T), move_to(S, T)]);
        holds(&zone, T, NEW);
    }

    #[test]
    fn an_unplug_in_a_replacing_move_names_both() {
        // Between the rename of the old one and the move: it is certain where the new one is.
        let counted = Arc::new(over(true));
        report(&counted, replace(true));
        let look = before(&counted, is_look, |call| *call == move_to(S, T));
        let zone = Arc::new(over(true).unplugged_at(ZoneCallKind::Look, look));

        let (reason, report) = failed(moved(&zone, &[S], replace(true)).0.result);

        let path = |path: &str| TextArg::Path(path.to_owned());
        let mut names_both = of_the_phone(LineKind::Failed, REPORT_LEFT_REPLACING, "a.jpg");
        names_both.text = names_both.text.with("old", path(OLD)).with("new", path(S));
        assert_eq!((reason, &report.lines[..]), (gone(), &[names_both][..]));
        assert_eq!(zone.acts(), [rename(T, OLD)]);
        stays(&zone, &report);
        holds(&zone, OLD, OLDER);
        zone.assert_kept();

        // At the move itself, which may have been done.
        let zone = Arc::new(over(true).unplugged_at(ZoneCallKind::MoveTo, 1));
        let (reason, report) = failed(moved(&zone, &[S], replace(true)).0.result);
        assert_eq!((reason, &report.lines[..]), (gone(), &[shown_at(OLD), either("a.jpg", S, T)][..]));
        stays(&zone, &report);
        holds(&zone, OLD, OLDER);
        zone.assert_kept();
    }

    #[test]
    fn a_lost_move_never_removes_the_old_one() {
        for over_one in [false, true] {
            let zone = if over_one { over(true) } else { phone(true) };
            let zone = Arc::new(zone.losing_the_answer(ZoneCallKind::MoveTo, 1));
            let replies = if over_one { replace(true) } else { Vec::new() };

            let (_, report) = failed(moved(&zone, &[S], replies).0.result);

            let old = over_one.then(|| shown_at(OLD));
            let lines: Vec<ReportLine> = old.into_iter().chain([either("a.jpg", S, T)]).collect();
            assert_eq!((report.items_done, &report.lines), (0, &lines));
            // It was done, and nobody said it.
            holds(&zone, T, NEW);
            assert_eq!(bytes_at(&zone, OLD), over_one.then(|| OLDER.to_vec()));
            assert!(matches!(zone.acts().last(), Some(ZoneCall::MoveTo { .. })));
            zone.assert_kept();
        }
        // Where the old one had to go first.
        let zone = Arc::new(over(false).losing_the_answer(ZoneCallKind::MoveTo, 1));
        let (_, report) = failed(moved(&zone, &[S], replace(false)).0.result);
        let not_known = line(LineKind::Failed, commander_core::REPORT_DELETED_FIRST_UNKNOWN, "a.jpg");
        assert_eq!((report.items_done, report.lines), (0, vec![either("a.jpg", S, T), not_known]));
        zone.assert_kept();
    }

    #[test]
    fn a_refused_keep_both_gives_the_source_its_name() {
        let zone = Arc::new(over(true).failing(ZoneCallKind::MoveTo, odd()));

        let report = report(&zone, vec![key(AnswerKey::KeepBoth), key(AnswerKey::Skip)]);

        assert_eq!(report.lines, [skipped(&odd(), "a.jpg")]);
        assert_eq!(zone.acts(), [rename(S, NUMBERED), move_to(NUMBERED, VISIBLE), rename(NUMBERED, S)]);
        stays(&zone, &report);
        holds(&zone, T, OLDER);
    }

    #[test]
    fn a_keep_both_that_cannot_be_undone_names_where_the_item_is() {
        // Another case of its name is a second entry of it, or an app's file has the name by then.
        let mine = over(true).failing(ZoneCallKind::MoveTo, odd()).with_second_entry(S, "A.JPG");
        let his = changing(ZoneCallKind::MoveTo, 1, over(true).failing(ZoneCallKind::MoveTo, odd()), |zone| {
            zone.write_over(S, file(b"his"));
        });
        for (zone, has_company) in [(Arc::new(mine), true), (his, false)] {
            let report = report(&zone, vec![key(AnswerKey::KeepBoth)]);

            assert_eq!(report.lines, [failed_with(&odd(), "a (2).jpg", PHONE_NAME)], "{has_company}");
            assert_eq!(report.items_done, 0);
            holds(&zone, NUMBERED, NEW);
            holds(&zone, T, OLDER);
        }
    }

    #[test]
    fn a_number_taken_in_either_folder_is_not_used() {
        let zone = over(true).with_node(NUMBERED, file(b"2")).with_node("/B/a (3).jpg", file(b"3"));
        let zone = Arc::new(zone);

        let report = report(&zone, vec![key(AnswerKey::KeepBoth)]);

        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert_eq!(zone.acts(), [rename(S, "/A/a (4).jpg"), move_to("/A/a (4).jpg", "/B/a (4).jpg")]);
        holds(&zone, NUMBERED, b"2");
    }

    #[test]
    fn keep_both_where_nothing_can_be_renamed_nor_copied_leaves_both_as_they_are() {
        for replies in [vec![key(AnswerKey::KeepBoth)], vec![key(AnswerKey::Replace), key(AnswerKey::KeepBoth)]] {
            let zone = Arc::new(over(false));
            let report = report(&zone, replies);
            assert_eq!(report.lines, [failed_with(&ZoneError::Unsupported, "a.jpg", PHONE_NAME)]);
            assert_eq!(zone.acts(), []);
            stays(&zone, &report);
        }
    }

    /// A phone that moves its items, cannot rename them, and copies within itself.
    fn copying(zone: MemoryZoneFiles) -> MemoryZoneFiles {
        zone.with_facts(|facts| facts.copies_within = true)
    }

    #[test]
    fn a_keep_both_by_a_copy_removes_the_source_only_after_the_copy_was_read() {
        // The copy has no file by the time it is read in its place.
        let build = copying(over(false)).with_leftover_acts(LeftoverActs::Done);
        let zone = changing(ZoneCallKind::Open, 2, build, |zone| zone.lose_file(VISIBLE));
        let report = report(&zone, vec![key(AnswerKey::KeepBoth)]);
        assert!(report.lines.contains(&changed("a.jpg")), "{:?}", report.lines);
        assert_eq!(zone.acts(), [within(S, VISIBLE)]);
        stays(&zone, &report);
        holds(&zone, T, OLDER);
    }

    #[test]
    fn where_a_keep_both_copies_the_question_says_the_lost_date_and_offers_the_verify() {
        let fields = |question: &Question| -> Vec<String> {
            let fields = question.view(QuestionId::new(1)).fields;
            fields.iter().map(|field| field.id.as_str().to_owned()).collect()
        };
        let with_verify = ["destination", "verify"];
        // Nothing is there, but something may come; and over an item.
        let (_, asked) = moved(&Arc::new(copying(phone(false))), &[S], Vec::new());
        assert_eq!(
            (fields(&asked[0]), notes(&asked[0])),
            (with_verify.map(str::to_owned).to_vec(), vec![zone_note(PHONE_NAME)])
        );
        let (_, asked) = moved(&Arc::new(copying(over(false))), &[S], vec![key(AnswerKey::Skip)]);
        let lost = keep_both_no_dates_note(PHONE_NAME);
        assert_eq!(fields(&asked[0]), with_verify);
        assert_eq!(notes(&asked[0]), [zone_note(PHONE_NAME), lost, conflicts_note(1)]);
        // A phone that renames copies nothing.
        let (_, asked) = moved(&Arc::new(copying(over(true))), &[S], vec![key(AnswerKey::Skip)]);
        assert_eq!((fields(&asked[0]), notes(&asked[0]).len()), (vec!["destination".to_owned()], 2));
    }

    #[test]
    fn a_verified_keep_both_by_a_copy_keeps_the_source_of_a_copy_that_differs() {
        // The proof of the source, then both sides whole: the copy is the third.
        let zone = changing(ZoneCallKind::Open, 2, copying(over(false)), |zone| {
            zone.write_over(VISIBLE, dated(b"neX", 1_780_272_000));
        });
        let verified = confirm(&[("verify", FieldValue::Check(true))]);
        let questions = ScriptedQuestions::new(vec![verified, key(AnswerKey::KeepBoth)]);
        let report = moved_by(&zone, &[S], &questions).0.result.unwrap();
        assert!(report.lines.contains(&line(LineKind::Failed, REPORT_FAILED_VERIFY, "a.jpg")), "{:?}", report.lines);
        stays(&zone, &report);
        zone.assert_kept();
    }

    #[test]
    fn a_keep_both_of_a_folder_stays_with_what_was_not_copied() {
        let zone = copying(empty(false)).with_node("/A/trip/a", file(b"a")).with_node("/A/trip/b", file(b"b"));
        let zone = zone.with_node("/B/trip", file(OLDER)).failing(ZoneCallKind::CopyWithin, odd());
        let zone = Arc::new(zone);

        let (ran, _) = moved(&zone, &["/A/trip"], vec![key(AnswerKey::KeepBoth), key(AnswerKey::Skip)]);

        let report = ran.result.unwrap();
        assert_eq!((report.items_done, report.lines), (0, vec![skipped(&odd(), "a"), undated("b")]));
        holds(&zone, "/A/trip/a", b"a");
        holds(&zone, "/B/trip (2)/b", b"b");
        holds(&zone, "/B/trip", OLDER);
        zone.assert_kept();
    }

    /// `/A/trip` of one file, to be kept beside a file of its name, and an item after it.
    fn trip_beside_a_file() -> MemoryZoneFiles {
        let zone = copying(empty(false)).with_node("/A/trip/a", file(b"a")).with_node("/B/trip", file(OLDER));
        zone.with_node("/A/z.jpg", file(b"z"))
    }

    #[test]
    fn a_folder_that_cannot_be_listed_for_a_keep_both_fails_alone() {
        // The names beside the number are read first.
        let zone = Arc::new(trip_beside_a_file().failing_at(ZoneCallKind::Children, 2, odd()));
        let (ran, _) = moved(&zone, &["/A/trip", "/A/z.jpg"], vec![key(AnswerKey::KeepBoth)]);
        let report = ran.result.unwrap();
        assert_eq!((report.done, report.lines.len()), (vec![PathBuf::from("/A/z.jpg")], 1));
        assert_eq!(report.lines[0].kind, LineKind::Failed);
        holds(&zone, "/A/trip/a", b"a");
        zone.assert_kept();
    }

    #[test]
    fn an_error_in_a_keep_both_may_be_answered_for_the_items_after_it() {
        let zone = Arc::new(trip_beside_a_file().failing(ZoneCallKind::CopyWithin, odd()));
        let replies = vec![key(AnswerKey::KeepBoth), key(AnswerKey::Skip)];
        let (_, asked) = moved(&zone, &["/A/trip", "/A/z.jpg"], replies);
        let answers = asked[2].view(QuestionId::new(1)).answers;
        assert!(answers.iter().any(|answer| answer.key == AnswerKey::SkipAll), "{answers:?}");
    }

    #[test]
    fn of_two_entries_moved_both_a_keep_both_says_nothing_of_the_other() {
        let zone = Arc::new(copying(over(false)).with_second_entry(S, "A.JPG"));
        let replies = vec![key(AnswerKey::KeepBoth), key(AnswerKey::Skip)];
        let (ran, _) = moved(&zone, &[S, "/A/A.JPG"], replies);
        let lines = ran.result.unwrap().lines;
        assert!(!lines.iter().any(|line| line.kind == LineKind::Note), "{lines:?}");
        holds(&zone, VISIBLE, NEW);
    }

    #[test]
    fn a_refused_move_leaves_the_existing_one_its_new_name_and_says_it() {
        let zone = Arc::new(over(true).failing(ZoneCallKind::MoveTo, odd()));

        let report = report(&zone, vec![key(AnswerKey::RenameExisting), key(AnswerKey::Skip)]);

        let renamed = kept(REPORT_KEPT_RENAMED, "a.jpg", Path::new(VISIBLE));
        assert_eq!(report.lines, [renamed, skipped(&odd(), "a.jpg")]);
        assert_eq!(zone.acts(), [rename(T, VISIBLE), move_to(S, T)]);
        stays(&zone, &report);
        holds(&zone, VISIBLE, OLDER);
    }

    #[test]
    fn without_a_rename_a_replace_asks_to_delete_first() {
        let zone = Arc::new(over(false));
        let (ran, asked) = moved(&zone, &[S], vec![key(AnswerKey::Replace), key(AnswerKey::Skip)]);
        let report = ran.result.unwrap();
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, "a.jpg")]);
        assert_eq!((asked.len(), zone.acts()), (3, Vec::new()));
        stays(&zone, &report);

        let zone = Arc::new(over(false));
        let report = super::report(&zone, replace(false));
        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert_eq!(zone.acts(), [removed(T), move_to(S, T)]);
        holds(&zone, T, NEW);
    }

    #[test]
    fn a_move_refused_after_the_old_one_was_deleted_says_that_it_went() {
        let zone = Arc::new(over(false).failing(ZoneCallKind::MoveTo, odd()));

        let report = report(&zone, [replace(false), vec![key(AnswerKey::Skip)]].concat());

        // Never called skipped: something was done.
        let gone = line(LineKind::Failed, REPORT_DELETED_FIRST, "a.jpg");
        assert_eq!(report.lines, [gone, failed_with(&odd(), "a.jpg", PHONE_NAME)]);
        assert_eq!(report.failed_again, 1);
        stays(&zone, &report);
    }

    #[test]
    fn an_old_one_that_is_listed_on_after_its_delete_is_not_moved_onto() {
        // Answered as done, and by the phone's word that it was only said.
        let listed_on = over(false).with_leftover_acts(LeftoverActs::Done);
        let listed_on = changing(ZoneCallKind::Remove, 1, listed_on, |zone| zone.lose_file(T));
        let only_said = Arc::new(over(false).failing(ZoneCallKind::Remove, ZoneError::OnlySaid));
        for zone in [listed_on, only_said] {
            let report = report(&zone, replace(false));
            assert_eq!(report.lines, [of_the_phone(LineKind::Failed, REPORT_FAILED_STILL_LISTED, "a.jpg")]);
            assert_eq!(zone.acts(), [removed(T)]);
            stays(&zone, &report);
        }
    }

    #[test]
    fn a_source_without_its_file_never_costs_the_last_copy() {
        use LeftoverActs::{Done, Refused};
        for renames in [true, false] {
            let mut ways = vec![replace(renames), vec![key(AnswerKey::KeepBoth)]];
            if renames {
                ways.push(vec![key(AnswerKey::RenameExisting)]);
            }
            for replies in ways {
                for (bytes, acts) in [(NEW, Refused), (NEW, Done), (&b""[..], Refused)] {
                    let zone = empty(renames).with_node(T, file(OLDER)).with_leftover(S, file(bytes));
                    let zone = Arc::new(zone.with_leftover_acts(acts));
                    let is_asked = acts == Refused;
                    let replies = [replies.clone(), vec![key(AnswerKey::Skip); usize::from(is_asked)]].concat();

                    let report = report(&zone, replies);

                    assert_eq!((report.items_done, report.lines.len()), (0, 1), "{:?}", report.lines);
                    assert!(is_asked || report.lines == [changed("a.jpg")], "{:?}", report.lines);
                    assert_eq!(zone.acts(), [], "{renames} {acts:?}");
                    holds(&zone, T, OLDER);
                }
            }
        }
    }

    #[test]
    fn an_old_entry_without_its_file_costs_a_move_nothing() {
        for (renames, acts) in
            [(true, LeftoverActs::Refused), (true, LeftoverActs::Done), (false, LeftoverActs::Refused)]
        {
            let answers = [AnswerKey::Replace, AnswerKey::RenameExisting];
            for answer in if renames { &answers[..] } else { &answers[..1] } {
                let zone = phone(renames).with_leftover(T, file(OLDER)).with_leftover_acts(acts);
                let zone = Arc::new(zone);
                let first = if *answer == AnswerKey::Replace { replace(renames) } else { vec![key(*answer)] };
                let is_asked = renames && acts == LeftoverActs::Refused;

                let report = report(&zone, [first, vec![key(AnswerKey::Skip); usize::from(is_asked)]].concat());

                assert_eq!(report.lines.len(), 1, "{renames} {acts:?} {:?}", report.lines);
                stays(&zone, &report);
                assert!(!zone.acts().iter().any(|act| matches!(act, ZoneCall::MoveTo { .. })));
            }
        }
    }

    #[test]
    fn a_move_never_replaces_what_does_not_stand_alone() {
        type Company = (fn(&MemoryZoneFiles), CoreKey, &'static str);
        let companies: [Company; 2] = [
            (|zone| zone.add_second_entry(T, "A.JPG"), REPORT_SKIPPED_ONE_FILE, "A.JPG"),
            (|zone| zone.add_twin(T, "a (2).jpg", file(b"twin")), REPORT_SKIPPED_TWIN, "a (2).jpg"),
        ];
        for renames in [true, false] {
            let answers = [AnswerKey::Replace, AnswerKey::RenameExisting];
            for answer in if renames { &answers[..] } else { &answers[..1] } {
                for (add, key_of_line, other) in companies {
                    let skipped = [beside(LineKind::Skipped, key_of_line, "a.jpg", other)];

                    let zone = Arc::new(over(renames));
                    add(&zone);
                    let report = report(&zone, vec![key(*answer)]);
                    assert_eq!((&report.lines[..], zone.acts()), (&skipped[..], Vec::new()), "{answer:?}");
                    stays(&zone, &report);

                    // Or it gets one after the question, as the source is read: before the old one's own act.
                    let zone = changing(ZoneCallKind::Open, 1, over(renames), add);
                    let replies = if *answer == AnswerKey::Replace { replace(renames) } else { vec![key(*answer)] };
                    let report = super::report(&zone, replies);
                    assert_eq!((&report.lines[..], zone.acts()), (&skipped[..], Vec::new()), "{answer:?}");
                    stays(&zone, &report);
                    holds(&zone, T, OLDER);
                }
            }
        }
    }

    #[test]
    fn an_old_one_listed_under_a_number_is_never_touched() {
        for renames in [true, false] {
            let zone = empty(renames).with_node("/A/a (2).jpg", file(NEW)).with_node(T, file(b"gone"));
            let zone = Arc::new(zone.with_twin(T, "a (2).jpg", file(OLDER)));
            take(&zone, T);
            let (ran, _) = moved(&zone, &[NUMBERED], vec![key(AnswerKey::Replace)]);

            let line = of_the_phone(LineKind::Skipped, REPORT_SKIPPED_NOT_ITS_NAME, "a (2).jpg");
            assert_eq!(ran.result.unwrap().lines, [line]);
            assert_eq!(zone.acts(), [removed(T)], "the test's own");
            holds(&zone, VISIBLE, OLDER);
        }
    }

    #[test]
    fn nothing_is_merged_into_a_folder_listed_under_a_number() {
        for renames in [true, false] {
            let zone = empty(renames).with_node("/A/trip (2)/x", file(b"x")).with_node("/B/trip/y", file(b"y"));
            let zone = Arc::new(zone.with_twin("/B/trip", "trip (2)", MemoryNode::Folder));

            let (ran, _) = moved(&zone, &["/A/trip (2)"], Vec::new());

            assert_eq!(
                ran.result.unwrap().lines,
                [beside(LineKind::Skipped, REPORT_SKIPPED_ONE_FOLDER, "trip (2)", "trip")]
            );
            assert_eq!(zone.acts(), []);

            // Also once the other one is gone: the number stays.
            take(&zone, "/B/trip/y");
            take(&zone, "/B/trip");
            let acts = zone.acts().len();
            let (ran, _) = moved(&zone, &["/A/trip (2)"], Vec::new());
            let line = of_the_phone(LineKind::Skipped, REPORT_SKIPPED_NOT_ITS_NAME_FOLDER, "trip (2)");
            assert_eq!((ran.result.unwrap().lines, zone.acts().len()), (vec![line], acts));
        }
    }

    #[test]
    fn nothing_is_merged_into_a_folder_that_may_be_one_with_another() {
        // `x` is listed in the other entry alone, so its name looks free in this one.
        type Company = (fn(MemoryZoneFiles) -> MemoryZoneFiles, &'static str);
        let companies: [Company; 2] = [
            (|zone| zone.with_second_entry("/B/trip", "TRIP"), "TRIP"),
            (|zone| zone.with_twin("/B/trip", "trip (2)", MemoryNode::Folder), "trip (2)"),
        ];
        for (add, other) in companies {
            for renames in [true, false] {
                // By the phone's own move, and by a copy within it, for a move and alone.
                for (moves, does) in [(true, move_of as fn(_, _) -> _), (false, move_of), (false, copy_of)] {
                    let zone = empty(renames).with_node("/A/trip/x", file(b"x")).with_node("/B/trip/y", file(b"y"));
                    let zone = add(zone.with_facts(|facts| (facts.moves, facts.copies_within) = (moves, true)));
                    let sides = sides(&[], zone);

                    let ran = sides.run(&does(vec![on_phone("/A/trip")], on_phone(B)), &answers(Vec::new()));

                    let report = ran.result.unwrap();
                    let left = beside(LineKind::Skipped, REPORT_SKIPPED_ONE_FOLDER, "trip", other);
                    assert_eq!((report.items_done, report.lines), (0, vec![left]));
                    sides.the_phone_is_untouched();
                }
            }
        }
    }

    #[test]
    fn a_file_does_not_make_room_by_renaming_the_folder_it_is_in() {
        // It would lie in the folder of the new name then.
        let zone = empty(true).with_node("/B/a.jpg/a.jpg", file(NEW));
        for zone in [zone, empty(true).with_node("/B/a.jpg/A.JPG", file(NEW)).ignoring_case()] {
            let zone = Arc::new(zone);
            let before = zone.files();
            let item = before.keys().find(|path| path.starts_with("/B/a.jpg") && path.components().count() == 4);
            let (item, name) = (item.unwrap().to_str().unwrap(), item.unwrap().file_name().unwrap().to_str().unwrap());

            let (ran, _) = moved(&zone, &[item], vec![key(AnswerKey::RenameExisting)]);

            let lines = [line(LineKind::Skipped, REPORT_SKIPPED_KIND_DIFFERS, name)];
            assert_eq!((ran.result.unwrap().lines, zone.acts()), (lines.to_vec(), Vec::new()));
            assert_eq!(zone.files(), before);
        }
    }

    /// A phone with two items of exactly the name `a.jpg`; the second, of the bytes `NEW`, is listed as `a (2).jpg`.
    fn two_of_one_name(renames: bool) -> MemoryZoneFiles {
        empty(renames).with_node(S, file(b"the first")).with_twin(S, "a (2).jpg", file(NEW))
    }

    #[test]
    fn a_numbered_source_is_refused_before_the_old_one_is_deleted() {
        for over_one in [true, false] {
            let zone = two_of_one_name(false);
            let zone = Arc::new(if over_one { zone.with_node(VISIBLE, file(OLDER)) } else { zone });
            let replies = if over_one { replace(false) } else { Vec::new() };

            let (ran, _) = moved(&zone, &[NUMBERED], replies);

            let lines = [failed_with(&ZoneError::Unsupported, "a (2).jpg", PHONE_NAME)];
            assert_eq!((ran.result.unwrap().lines, zone.acts()), (lines.to_vec(), Vec::new()));
            assert_eq!(bytes_at(&zone, VISIBLE), over_one.then(|| OLDER.to_vec()));
            holds(&zone, NUMBERED, NEW);
        }
    }

    #[test]
    fn a_numbered_source_keeps_its_listed_name_when_the_move_is_refused() {
        let zone = two_of_one_name(true).with_node(VISIBLE, file(OLDER)).failing(ZoneCallKind::MoveTo, odd());
        let zone = Arc::new(zone);

        let (ran, _) = moved(&zone, &[NUMBERED], vec![key(AnswerKey::Replace), key(AnswerKey::Skip)]);

        assert_eq!(ran.result.unwrap().lines, [skipped(&odd(), "a (2).jpg")]);
        holds(&zone, NUMBERED, NEW);
        holds(&zone, S, b"the first");
        holds(&zone, VISIBLE, OLDER);
        let source = zone.look(Path::new(NUMBERED), &CancelToken::new()).unwrap().unwrap();
        assert!(source.own_name);
        zone.assert_kept();
    }

    #[test]
    fn an_item_listed_under_a_number_is_named_so_before_it_moves() {
        let itself = rename(NUMBERED, NUMBERED);
        let zone = Arc::new(two_of_one_name(true));
        let (ran, _) = moved(&zone, &[S, NUMBERED], Vec::new());
        assert_eq!(ran.result.unwrap().items_done, 2);
        assert_eq!(zone.acts(), [move_to(S, T), itself.clone(), move_to(NUMBERED, VISIBLE)]);
        holds(&zone, T, b"the first");
        holds(&zone, VISIBLE, NEW);

        let zone = Arc::new(two_of_one_name(true).with_node(VISIBLE, file(OLDER)));
        let (ran, _) = moved(&zone, &[NUMBERED], replace(true));
        assert_eq!(ran.result.unwrap().items_done, 1);
        let hidden = "/B/.a (2).jpg.ccold-1-1";
        let order = [itself, rename(VISIBLE, hidden), move_to(NUMBERED, VISIBLE), removed(hidden)];
        assert_eq!(zone.acts(), order);
        holds(&zone, VISIBLE, NEW);
    }

    #[test]
    fn one_of_two_entries_moved_alone_is_said_in_the_question() {
        for renames in [true, false] {
            let zone = Arc::new(phone(renames).with_second_entry(S, "A.JPG"));

            let (ran, asked) = moved(&zone, &[S], Vec::new());

            let note = one_file_note("a.jpg", "A.JPG", PHONE_NAME);
            assert_eq!(notes(&asked[0]), [zone_note(PHONE_NAME), note]);
            let report = ran.result.unwrap();
            let taken = beside(LineKind::Note, REPORT_ONE_FILE_TAKEN, "a.jpg", "A.JPG");
            assert_eq!((report.items_done, report.lines), (1, vec![taken]));
            holds(&zone, T, NEW);
        }
    }

    #[test]
    fn another_case_at_the_target_is_asked_about() {
        for renames in [true, false] {
            let zone = Arc::new(phone(renames).with_node("/B/A.JPG", file(OLDER)).ignoring_case());

            let report = report(&zone, vec![key(AnswerKey::Skip)]);

            assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, "a.jpg")]);
            assert_eq!(zone.acts(), []);
            holds(&zone, "/B/A.JPG", OLDER);
        }
        // Replaced, the new one has its own name.
        let zone = Arc::new(phone(true).with_node("/B/A.JPG", file(OLDER)).ignoring_case());
        assert_eq!(report(&zone, replace(true)).items_done, 1);
        let hidden = "/B/.A.JPG.ccold-1-1";
        assert_eq!(zone.acts(), [rename("/B/A.JPG", hidden), move_to(S, T), removed(hidden)]);
        holds(&zone, T, NEW);
    }

    #[test]
    fn a_name_taken_meanwhile_is_asked_about() {
        for renames in [true, false] {
            let zone = phone(renames).adding_before(ZoneCallKind::MoveTo, 1, T, file(OLDER));
            let zone = Arc::new(zone);
            let report = report(&zone, vec![key(AnswerKey::Skip)]);
            assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, "a.jpg")]);
            stays(&zone, &report);
            holds(&zone, T, OLDER);
        }
    }

    #[test]
    fn a_name_that_is_always_called_taken_never_holds_the_run() {
        for renames in [true, false] {
            let zone = (1..=3).fold(phone(renames), |zone, _| zone.failing(ZoneCallKind::MoveTo, ZoneError::Exists));
            let zone = Arc::new(zone);
            let report = report(&zone, Vec::new());
            assert_eq!(report.lines, [line(LineKind::Failed, REPORT_FAILED_EXISTS, "a.jpg")]);
            assert_eq!(zone.acts().len(), 3);
            stays(&zone, &report);
        }
    }

    #[test]
    fn a_file_and_a_folder_never_replace_each_other() {
        let file_over_folder = phone(true).with_node("/B/a.jpg/x", file(b"x"));
        let folder_over_file = empty(true).with_node("/A/a.jpg/x", file(b"x")).with_node(T, file(OLDER));
        for zone in [file_over_folder, folder_over_file] {
            // Answered for all where it fits.
            let zone = zone.with_node("/A/0.jpg", file(b"0")).with_node("/B/0.jpg", file(b"old 0"));
            let (zone, before) = (Arc::new(zone), [bytes_at(&phone(true), S), Some(OLDER.to_vec())]);
            let (ran, _) = moved(&zone, &["/A/0.jpg", S], vec![for_all(AnswerKey::Replace)]);
            let report = ran.result.unwrap();
            assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_KIND_DIFFERS, "a.jpg")]);
            assert_eq!(zone.acts().len(), 3, "those of the first");
            assert!(before.contains(&bytes_at(&zone, S).or_else(|| bytes_at(&zone, T))));
        }
    }

    #[test]
    fn what_this_run_moved_is_never_replaced_by_a_later_item() {
        let zone = empty(true).with_node(S, file(NEW)).with_node("/C/a.jpg", file(b"later"));
        let zone = Arc::new(zone);
        let (ran, _) = moved(&zone, &[S, "/C/a.jpg"], vec![for_all(AnswerKey::Replace)]);
        let report = ran.result.unwrap();
        assert_eq!(report.items_done, 1);
        assert_eq!(report.lines, [line(LineKind::Failed, REPORT_FAILED_EXISTS, "a.jpg")]);
        holds(&zone, T, NEW);
        holds(&zone, "/C/a.jpg", b"later");
    }

    /// `/A/trip` with `a`, `b` and `in/c`, and a `/B/trip` with `b`.
    fn trips(renames: bool) -> MemoryZoneFiles {
        empty(renames)
            .with_node("/A/trip/a", file(b"a"))
            .with_node("/A/trip/b", file(b"b"))
            .with_node("/A/trip/in/c", file(b"c"))
            .with_node("/B/trip/b", file(OLDER))
    }

    #[test]
    fn a_merged_folder_stays_with_what_was_not_moved() {
        for renames in [true, false] {
            let zone = Arc::new(trips(renames));
            let (ran, _) = moved(&zone, &["/A/trip"], vec![key(AnswerKey::Skip)]);
            let report = ran.result.unwrap();
            assert_eq!(report.items_done, 0);
            assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, "b")]);
            let acts = [move_to("/A/trip/a", "/B/trip/a"), move_to("/A/trip/in", "/B/trip/in")];
            assert_eq!(zone.acts(), acts);
            assert_eq!((report.done, report.moved_inside), (Vec::new(), vec![PathBuf::from("/A/trip/in")]));
            holds(&zone, "/A/trip/b", b"b");
            holds(&zone, "/B/trip/b", OLDER);
        }
    }

    #[test]
    fn a_merged_folder_that_gained_something_stays_and_is_said() {
        let trip = || empty(true).with_node("/A/trip/a", file(b"a")).with_node("/B/trip", MemoryNode::Folder);
        let zone = Arc::new(trip().adding_before(ZoneCallKind::MoveTo, 1, "/A/trip/late", file(b"late")));
        let (ran, _) = moved(&zone, &["/A/trip"], Vec::new());
        let report = ran.result.unwrap();
        assert_eq!(report.items_done, 0);
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_KEPT_NEW_ITEMS, "trip")]);
        holds(&zone, "/A/trip/late", b"late");
        holds(&zone, "/B/trip/a", b"a");
        zone.assert_kept();
    }

    #[test]
    fn a_merged_folder_that_may_be_one_with_another_stays() {
        // What an app put into the other entry alone would go with the folder of this one.
        let zone = empty(true).with_node("/A/trip/a", file(b"a")).with_node("/B/trip", MemoryNode::Folder);
        let zone = Arc::new(zone.with_twin("/A/trip", "trip (2)", MemoryNode::Folder));
        zone.write_over("/A/trip (2)/his", file(b"his"));

        let (ran, _) = moved(&zone, &["/A/trip"], Vec::new());

        let report = ran.result.unwrap();
        let kept = beside(LineKind::Skipped, REPORT_KEPT_ONE_FOLDER, "trip", "trip (2)");
        assert_eq!((report.items_done, report.lines), (0, vec![kept]));
        assert_eq!(zone.acts(), [move_to("/A/trip/a", "/B/trip/a")]);
        zone.assert_kept();
    }

    #[test]
    fn a_retry_after_the_old_one_was_deleted_goes_on_to_the_free_name() {
        let zone = Arc::new(over(false).failing(ZoneCallKind::MoveTo, odd()));
        let report = report(&zone, [replace(false), vec![key(AnswerKey::Retry)]].concat());
        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert_eq!(zone.acts(), [removed(T), move_to(S, T), move_to(S, T)]);
        holds(&zone, T, NEW);
    }

    #[test]
    fn another_old_one_after_the_first_was_deleted_is_asked_about() {
        let zone = Arc::new(over(false).adding_before(ZoneCallKind::MoveTo, 1, T, file(b"his")));
        let report = report(&zone, [replace(false), vec![key(AnswerKey::Skip)]].concat());
        let deleted = line(LineKind::Failed, REPORT_DELETED_FIRST, "a.jpg");
        let not_moved = line(LineKind::Failed, REPORT_SKIPPED_ANSWERED, "a.jpg");
        assert_eq!(report.lines, [deleted, not_moved]);
        stays(&zone, &report);
        holds(&zone, T, b"his");
    }

    #[test]
    fn a_merged_folder_that_cannot_go_is_a_failed_item_of_its_own() {
        // The file moved and its old one stays, said; then the folder itself is refused.
        let zone = empty(true).with_node("/A/trip/a", file(b"a")).with_node("/B/trip/a", file(OLDER));
        let zone = zone.failing_at(ZoneCallKind::Remove, 1, ZoneError::OnlySaid);
        let zone = Arc::new(zone.failing_at(ZoneCallKind::Remove, 2, ZoneError::PermissionDenied));
        let (ran, _) = moved(&zone, &["/A/trip"], replace(true));
        let report = ran.result.unwrap();
        let kinds: Vec<LineKind> = report.lines.iter().map(|line| line.kind).collect();
        assert_eq!((kinds, report.failed_again), (vec![LineKind::Failed; 2], 0), "{:?}", report.lines);
        zone.assert_kept();
    }

    #[test]
    fn a_merged_folder_that_is_listed_on_is_said_and_not_counted() {
        let trip = || empty(true).with_node("/A/trip/a", file(b"a")).with_node("/B/trip", MemoryNode::Folder);
        let zone = Arc::new(trip().failing(ZoneCallKind::Remove, ZoneError::OnlySaid));
        // The next item goes all the same.
        let zone = Arc::new(Arc::into_inner(zone).unwrap().with_node(S, file(NEW)));
        let (ran, _) = moved(&zone, &["/A/trip", S], Vec::new());
        let report = ran.result.unwrap();
        assert_eq!(report.done, [PathBuf::from(S)]);
        assert_eq!(report.lines, [failed_with(&ZoneError::Unconfirmed, "trip", PHONE_NAME)]);
        zone.assert_kept();
    }

    #[test]
    fn a_folder_that_is_another_by_now_gets_nothing() {
        for renames in [true, false] {
            let zone = changing(ZoneCallKind::MoveTo, 1, phone(renames), |zone| {
                take(zone, B);
                zone.write_over("/B/his.jpg", file(b"his"));
            });
            let report = report(&zone, Vec::new());
            assert_eq!(report.lines, [changed("a.jpg")]);
            stays(&zone, &report);
            assert_eq!(bytes_at(&zone, T), None);
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn keep_both_names_the_item_kept_beside() {
        let zone = Arc::new(over(true));

        let report = report(&zone, vec![key(AnswerKey::KeepBoth)]);

        assert_eq!(report.kept_both, [PathBuf::from(S)]);
    }

    #[test]
    fn a_move_is_one_act() {
        for renames in [true, false] {
            let zone = Arc::new(phone(renames).with_node("/A/trip/in/x", file(b"x")));

            let (ran, asked) = moved(&zone, &[S, "/A/trip"], Vec::new());

            let report = ran.result.unwrap();
            assert_eq!((report.items_done, &report.lines), (2, &Vec::new()));
            assert_eq!(report.done, [S, "/A/trip"].map(PathBuf::from));
            assert_eq!(zone.acts(), [move_to(S, T), move_to("/A/trip", "/B/trip")]);
            holds(&zone, T, NEW);
            holds(&zone, "/B/trip/in/x", b"x");
            // A folder is one item, not walked, so nobody knows its size.
            let QuestionBody::Transfer { size, count, notes, .. } = asked[0].view(QuestionId::new(1)).body else {
                unreachable!()
            };
            assert_eq!((size, count, notes), (None, 2, vec![zone_note(PHONE_NAME)]));
            // No byte is copied, so there is nothing to verify.
            let fields = asked[0].view(QuestionId::new(1)).fields;
            assert_eq!(fields.iter().map(|field| field.id.as_str()).collect::<Vec<_>>(), ["destination"]);
            assert!(ran.progress.iter().all(|told| told.bytes_total.is_none_or(|bytes| bytes.get() == 0)));
            zone.assert_kept();
        }
    }

    #[test]
    fn a_move_needs_no_room() {
        let zone = Arc::new(over(true).with_facts(|facts| facts.free = Some(commander_core::ByteSize::new(0))));
        let (ran, asked) = moved(&zone, &[S], replace(true));
        assert_eq!(ran.result.unwrap().items_done, 1);
        assert_eq!(notes(&asked[0]), [zone_note(PHONE_NAME), conflicts_note(1)]);
    }

    #[test]
    fn replace_moves_between_the_two_renames_of_the_old_one() {
        let zone = Arc::new(over(true));
        let report = report(&zone, replace(true));
        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert_eq!(zone.acts(), [rename(T, OLD), move_to(S, T), removed(OLD)]);
        assert_eq!(zone.files().into_keys().collect::<Vec<_>>(), ["/A", B, T].map(PathBuf::from));
        holds(&zone, T, NEW);
    }

    #[test]
    fn keep_both_numbers_the_source_in_its_own_folder_first() {
        let zone = Arc::new(over(true));
        let report = report(&zone, vec![key(AnswerKey::KeepBoth)]);
        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert_eq!(zone.acts(), [rename(S, NUMBERED), move_to(NUMBERED, VISIBLE)]);
        holds(&zone, T, OLDER);
        holds(&zone, VISIBLE, NEW);
    }

    #[test]
    fn keep_both_copies_within_then_removes_where_nothing_can_be_renamed() {
        for replies in [vec![key(AnswerKey::KeepBoth)], vec![key(AnswerKey::Replace), key(AnswerKey::KeepBoth)]] {
            let zone = Arc::new(over(false).with_facts(|facts| facts.copies_within = true));
            let report = report(&zone, replies);
            assert_eq!((report.items_done, report.done), (1, vec![PathBuf::from(S)]));
            assert_eq!(report.lines, [undated("a.jpg")]);
            assert_eq!(zone.acts(), [within(S, VISIBLE), removed(S)]);
            holds(&zone, T, OLDER);
            holds(&zone, VISIBLE, NEW);
        }
        // A folder that meets a file, all in it.
        let zone = empty(false).with_facts(|facts| facts.copies_within = true);
        let zone = Arc::new(zone.with_node("/A/trip/in/x", file(b"x")).with_node("/B/trip", file(OLDER)));
        let (ran, _) = moved(&zone, &["/A/trip"], vec![key(AnswerKey::KeepBoth)]);
        assert_eq!(ran.result.unwrap().done, [PathBuf::from("/A/trip")]);
        holds(&zone, "/B/trip (2)/in/x", b"x");
        assert_eq!(zone.files().keys().filter(|path| path.starts_with("/A")).count(), 1);
    }

    #[test]
    fn without_the_move_it_copies_within_then_removes() {
        for renames in [true, false] {
            let zone = phone(renames).with_node("/A/trip/x", file(b"x"));
            let zone = Arc::new(zone.with_facts(|facts| (facts.moves, facts.copies_within) = (false, true)));
            let (ran, _) = moved(&zone, &[S, "/A/trip"], Vec::new());
            let report = ran.result.unwrap();
            assert_eq!((report.items_done, report.lines), (2, vec![undated("a.jpg"), undated("x")]));
            let hidden = "/B/.a.jpg.ccpart-1-1";
            let first = if renames { vec![within(S, hidden), rename(hidden, T)] } else { vec![within(S, T)] };
            assert_eq!(zone.acts()[..first.len()], first);
            assert_eq!(zone.acts()[first.len()], removed(S));
            assert_eq!(zone.acts().last(), Some(&removed("/A/trip")));
            holds(&zone, T, NEW);
            holds(&zone, "/B/trip/x", b"x");
        }
    }

    #[test]
    fn rename_the_existing_makes_room() {
        let zone = Arc::new(over(true));
        let report = report(&zone, vec![key(AnswerKey::RenameExisting)]);
        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert_eq!(zone.acts(), [rename(T, VISIBLE), move_to(S, T)]);
        holds(&zone, T, NEW);
        holds(&zone, VISIBLE, OLDER);
    }

    #[test]
    fn merges_two_folders() {
        for renames in [true, false] {
            let zone = empty(renames)
                .with_node("/A/trip/a", file(b"a"))
                .with_node("/A/trip/in/b", file(b"b"))
                .with_node("/A/trip/none", MemoryNode::Folder)
                .with_node("/B/trip/in/his", file(b"his"));
            let zone = Arc::new(zone);

            let (ran, asked) = moved(&zone, &["/A/trip"], Vec::new());

            let report = ran.result.unwrap();
            assert_eq!((report.items_done, &report.lines, asked.len()), (1, &Vec::new(), 1));
            assert_eq!(report.done, [PathBuf::from("/A/trip")]);
            let order = [
                move_to("/A/trip/a", "/B/trip/a"),
                move_to("/A/trip/in/b", "/B/trip/in/b"),
                removed("/A/trip/in"),
                move_to("/A/trip/none", "/B/trip/none"),
                removed("/A/trip"),
            ];
            assert_eq!(zone.acts(), order);
            for (path, bytes) in [("/B/trip/a", b"a"), ("/B/trip/in/b", b"b")] {
                holds(&zone, path, bytes);
            }
            holds(&zone, "/B/trip/in/his", b"his");
        }
    }

    #[test]
    fn its_own_folder_does_nothing() {
        for renames in [true, false] {
            let zone = Arc::new(phone(renames).with_node("/B/b.jpg", file(b"b")));
            let (ran, asked) = moved_by(&zone, &["/B/b.jpg"], &ScriptedQuestions::new(Vec::new()));
            assert_eq!((ran.result, asked), (Ok(OperationReport::default()), Vec::new()));
            assert_eq!(zone.acts(), []);
        }
    }
}
