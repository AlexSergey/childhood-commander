//! The permanent delete on a zone off the disk, which has no Trash: what is asked, what goes and in which order, and
//! what stays after each stop. Every refusal and every Cancel leaves the zone as it was.

use std::path::PathBuf;
use std::sync::Arc;

use commander_core::{
    AnswerKey, ByteSize, CancelToken, DeleteMode, EntryKind, LineKind, OPERATION_REFUSED_DEVELOPMENT,
    OPERATION_REFUSED_NO_TRASH, OPERATION_REFUSED_READ_ONLY_ZONE, OPERATION_STOPPED, OPERATION_ZONE_GONE, Operation,
    OperationError, Phase, QuestionBody, REPORT_KEPT_NEW_ITEMS, REPORT_NOT_LOOKED_AGAIN, REPORT_SKIPPED_CHANGED,
    ReportLine, SourceError, Text, TextArg, ZoneError, ZoneFiles, core_text, delete_question, one_file_note,
};
use commander_testing::{
    LeftoverActs, MemoryNode, MemoryZoneFiles, ScriptedQuestions, ScriptedReply, ZoneCall, ZoneCallKind, remove_item,
};

use super::plan::{Says, holding_itself};
use super::support::{PHONE_NAME, Sides, failed, failed_with, file, missing, on_phone, sides};
use crate::copying::{cancelled, key, line};
use crate::support::{Meanwhile, Ran, confirm};

/// `/x` with the folder `in` of two files and the file `c.jpg`, and `/d.jpg` beside it: 1, 2, 3 and 4 bytes.
fn tree() -> MemoryZoneFiles {
    MemoryZoneFiles::new(&[])
        .with_node("/x/in/a.jpg", file(b"a"))
        .with_node("/x/in/b.jpg", file(b"bb"))
        .with_node("/x/c.jpg", file(b"ccc"))
        .with_node("/d.jpg", file(b"dddd"))
}

fn delete(items: &[&str], mode: DeleteMode) -> Operation {
    Operation::Delete { items: items.iter().map(|item| on_phone(item)).collect(), mode }
}

fn permanently(items: &[&str]) -> Operation {
    delete(items, DeleteMode::Permanent)
}

/// `items` of `phone` deleted for good, the question answered with yes and every later one with `replies`.
#[track_caller]
fn deleted(phone: &Arc<MemoryZoneFiles>, items: &[&str], replies: Vec<ScriptedReply>) -> Ran {
    let questions = ScriptedQuestions::new([vec![confirm(&[])], replies].concat());
    let ran = sides(&[], Arc::clone(phone)).run(&permanently(items), &questions);
    assert_eq!(questions.refused(), []);
    ran
}

/// As `deleted`, `change` made while the question is open.
#[track_caller]
fn deleted_after(phone: &Arc<MemoryZoneFiles>, items: &[&str], change: impl FnOnce(&MemoryZoneFiles) + Send) -> Ran {
    let questions = Meanwhile::new(vec![confirm(&[])], 0, || change(phone));
    let ran = sides(&[], Arc::clone(phone)).run(&permanently(items), &questions);
    assert_eq!(questions.questions().len(), 1);
    ran
}

fn removed(paths: &[&str]) -> Vec<ZoneCall> {
    paths.iter().map(|path| ZoneCall::Remove(path.into())).collect()
}

fn paths(zone: &MemoryZoneFiles) -> Vec<String> {
    zone.files().into_keys().map(|path| path.to_string_lossy().into_owned()).collect()
}

fn done(paths: &[&str]) -> Vec<PathBuf> {
    paths.iter().map(PathBuf::from).collect()
}

fn of_the_phone(key: commander_core::CoreKey) -> Text {
    core_text(key).with("zone", TextArg::Text(PHONE_NAME.to_owned()))
}

fn skipped(item: &str) -> ReportLine {
    line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, item)
}

/// The line of an act on `item` that nobody answered.
fn unknown(item: &str) -> ReportLine {
    failed_with(&ZoneError::Unconfirmed, item, PHONE_NAME)
}

fn odd() -> ZoneError {
    ZoneError::Failed { kind: "odd".to_owned() }
}

/// An app on the phone takes the file or the empty folder `path` away.
fn take_away(zone: &MemoryZoneFiles, path: &str) {
    let item = zone.look(path.as_ref(), &CancelToken::new()).unwrap().unwrap();
    remove_item(zone, &item).unwrap();
}

/// What `operation` ends with, refused before any question; nothing changed.
#[track_caller]
fn refused_unasked(sides: &Sides, operation: &Operation) -> Text {
    let questions = ScriptedQuestions::new(vec![confirm(&[])]);
    let ran = sides.run(operation, &questions);
    assert_eq!(questions.questions(), []);
    sides.nothing_changed();
    match ran.result {
        Err(OperationError::Refused { reason }) => reason,
        other => unreachable!("{other:?}"),
    }
}

/// The notes in the question of a delete of `items`, which is cancelled.
#[track_caller]
fn notes(phone: MemoryZoneFiles, items: &[&str]) -> Vec<Text> {
    let (sides, questions) = (sides(&[], phone), ScriptedQuestions::new(vec![key(AnswerKey::Cancel)]));
    cancelled(sides.run(&permanently(items), &questions).result);
    sides.nothing_changed();
    match questions.questions()[0].body() {
        QuestionBody::Delete { notes, .. } => notes.clone(),
        other => unreachable!("{other:?}"),
    }
}

mod negative {
    use super::*;

    #[test]
    fn a_delete_to_the_trash_is_refused_before_any_question() {
        let sides = sides(&[], tree());

        let reason = refused_unasked(&sides, &delete(&["/x", "/d.jpg"], DeleteMode::Trash));

        assert_eq!(reason, of_the_phone(OPERATION_REFUSED_NO_TRASH));
        assert_eq!(sides.phone.calls(), []);
    }

    #[test]
    fn a_read_only_zone_is_refused() {
        let sides = sides(&[], tree().with_facts(|facts| facts.read_only = true));
        assert_eq!(refused_unasked(&sides, &permanently(&["/x"])), of_the_phone(OPERATION_REFUSED_READ_ONLY_ZONE));
    }

    #[test]
    fn a_zone_the_rule_does_not_name_is_refused() {
        let sides = sides(&[], tree()).read_only();

        for mode in [DeleteMode::Permanent, DeleteMode::Trash] {
            assert_eq!(refused_unasked(&sides, &delete(&["/x"], mode)), of_the_phone(OPERATION_REFUSED_DEVELOPMENT));
        }
        assert_eq!(sides.phone.calls(), []);
    }

    #[test]
    fn a_missing_item_refuses_the_run() {
        assert_eq!(refused_unasked(&sides(&[], tree()), &permanently(&["/d.jpg", "/gone"])), missing("/gone"));
    }

    #[test]
    fn a_folder_that_holds_itself_is_refused() {
        let sides = sides(&[], tree().with_node("/x/loop", MemoryNode::Folder));
        let files = Says(Arc::clone(&sides.phone), holding_itself);
        let sides = sides.through(Arc::new(files));

        let malformed = ZoneError::Failed { kind: "malformed".to_owned() };
        assert_eq!(refused_unasked(&sides, &permanently(&["/x"])), malformed.text("loop", PHONE_NAME));
    }

    #[test]
    fn the_permanent_delete_defaults_to_cancel() {
        let (sides, questions) = (sides(&[], tree()), ScriptedQuestions::new(Vec::new()));

        cancelled(sides.run(&permanently(&["/x"]), &questions).result);

        let asked = questions.questions();
        assert_eq!((asked.len(), asked[0].default()), (1, AnswerKey::Cancel));
        sides.nothing_changed();
    }

    #[test]
    fn cancel_on_the_question_changes_nothing() {
        let (sides, questions) = (sides(&[], tree()), ScriptedQuestions::new(vec![key(AnswerKey::Cancel)]));

        let report = cancelled(sides.run(&permanently(&["/x", "/d.jpg"]), &questions).result);

        assert_eq!(report, commander_core::OperationReport::default());
        sides.nothing_changed();
    }

    #[test]
    fn a_folder_that_gained_an_item_after_the_question_stays() {
        let phone = Arc::new(tree());

        let ran = deleted_after(&phone, &["/x", "/d.jpg"], |phone| phone.write_over("/x/in/new.jpg", file(b"new")));

        let report = ran.result.unwrap();
        assert_eq!(paths(&phone), ["/x", "/x/in", "/x/in/new.jpg"]);
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_KEPT_NEW_ITEMS, "in")]);
        assert_eq!((report.items_done, report.done), (1, done(&["/d.jpg"])));
        // The folder above it is never tried.
        assert_eq!(phone.acts(), removed(&["/x/in/b.jpg", "/x/in/a.jpg", "/x/in", "/x/c.jpg", "/d.jpg"]));
        phone.assert_kept();
    }

    #[test]
    fn a_folder_that_gained_an_item_right_before_its_own_delete_stays() {
        let phone = Arc::new(tree().adding_before(ZoneCallKind::Remove, 4, "/x/new.jpg", file(b"new")));

        let report = deleted(&phone, &["/x"], Vec::new()).result.unwrap();

        assert_eq!(paths(&phone), ["/d.jpg", "/x", "/x/new.jpg"]);
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_KEPT_NEW_ITEMS, "x")]);
        assert_eq!((report.items_done, report.done), (0, Vec::new()));
        // What went is counted, and no more.
        assert_eq!(report.bytes_done, ByteSize::new(6));
        phone.assert_kept();
    }

    #[test]
    fn an_item_replaced_after_the_question_is_skipped() {
        let written_over = |phone: &MemoryZoneFiles| phone.write_over("/d.jpg", file(b"another"));
        let another = |phone: &MemoryZoneFiles| {
            take_away(phone, "/d.jpg");
            // Of the same name, size and date.
            phone.write_over("/d.jpg", file(b"DDDD"));
        };
        for change in [written_over as fn(&MemoryZoneFiles), another] {
            let phone = Arc::new(tree());

            let report = deleted_after(&phone, &["/d.jpg"], change).result.unwrap();

            assert_eq!(report.lines, [skipped("d.jpg")]);
            assert_eq!((report.items_done, report.bytes_done), (0, ByteSize::new(0)));
            assert!(paths(&phone).contains(&"/d.jpg".to_owned()));
            phone.assert_kept();
        }
    }

    #[test]
    fn an_item_found_under_another_path_is_skipped_and_is_not_in_the_question() {
        let phone = || tree().with_node("/OTHER.JPG", file(b"his")).ignoring_case();
        let (alone, questions) = (sides(&[], phone()), ScriptedQuestions::new(Vec::new()));
        let report = alone.run(&permanently(&["/other.jpg"]), &questions).result.unwrap();
        assert_eq!(
            (report.items_done, report.lines, questions.questions()),
            (0, vec![skipped("other.jpg")], Vec::new())
        );
        alone.nothing_changed();

        let (sides, questions) = (sides(&[], phone()), ScriptedQuestions::new(vec![confirm(&[])]));
        let report = sides.run(&permanently(&["/other.jpg", "/d.jpg"]), &questions).result.unwrap();
        assert_eq!((report.done, report.lines), (done(&["/d.jpg"]), vec![skipped("other.jpg")]));
        match questions.questions()[0].body() {
            QuestionBody::Delete { count: 1, names, .. } => assert_eq!(names, &["d.jpg"]),
            other => unreachable!("{other:?}"),
        }
        assert!(sides.phone.files().contains_key(&PathBuf::from("/OTHER.JPG")));
    }

    #[test]
    fn an_item_gone_is_skipped() {
        let phone = Arc::new(tree());

        let ran = deleted_after(&phone, &["/d.jpg", "/x/c.jpg"], |phone| take_away(phone, "/d.jpg"));

        let report = ran.result.unwrap();
        assert_eq!(report.lines, [skipped("d.jpg")]);
        assert_eq!((report.items_done, report.done), (1, done(&["/x/c.jpg"])));
        phone.assert_kept();
    }

    #[test]
    fn an_item_of_an_earlier_connection_is_skipped() {
        let phone = Arc::new(tree());
        let before = phone.files();

        let report = deleted_after(&phone, &["/x/in", "/d.jpg"], MemoryZoneFiles::replug).result.unwrap();

        assert_eq!(report.lines, [skipped("b.jpg"), skipped("a.jpg"), skipped("d.jpg")]);
        assert_eq!(report.items_done, 0);
        assert_eq!(phone.files(), before);
        phone.assert_kept();
    }

    #[test]
    fn a_lost_answer_is_unknown_and_nothing_more_is_tried() {
        let phone = Arc::new(tree().losing_the_answer(ZoneCallKind::Remove, 2));

        let (reason, report) = failed(deleted(&phone, &["/x", "/d.jpg"], Vec::new()).result);

        assert_eq!(reason, Text::new(SourceError::Silent.text()));
        assert_eq!(report.lines, [unknown("a.jpg")]);
        assert_eq!((report.items_done, report.bytes_done), (0, ByteSize::new(2)));
        assert_eq!(phone.acts(), removed(&["/x/in/b.jpg", "/x/in/a.jpg"]));
        phone.assert_kept();
    }

    #[test]
    fn whatever_says_no_end_of_an_act_is_unknown_and_never_not_done() {
        for error in [ZoneError::Unconfirmed, ZoneError::Silent, ZoneError::Gone, ZoneError::Busy, ZoneError::Locked] {
            let phone = Arc::new(tree().failing(ZoneCallKind::Remove, error.clone()));

            let (reason, report) = failed(deleted(&phone, &["/d.jpg", "/x"], Vec::new()).result);

            assert_eq!(report.lines, [unknown("d.jpg")], "{error:?}");
            assert!(!reason.key().as_str().contains("refused"), "{reason:?}");
            assert_eq!(phone.acts(), removed(&["/d.jpg"]), "{error:?}");
            phone.assert_kept();
        }
    }

    #[test]
    fn a_refusal_after_an_act_never_says_that_nothing_was_done() {
        let (sides, questions) = (sides(&[], tree()).changeable_for(2), ScriptedQuestions::new(vec![confirm(&[])]));

        let (reason, report) = failed(sides.run(&permanently(&["/d.jpg", "/x"]), &questions).result);

        assert_eq!(reason, core_text(OPERATION_STOPPED).with("path", TextArg::Path("/x/in/b.jpg".to_owned())));
        assert_eq!((report.items_done, report.done), (1, done(&["/d.jpg"])));
        assert_eq!(sides.phone.acts(), removed(&["/d.jpg"]));
        sides.phone.assert_kept();
    }

    #[test]
    fn an_unplug_between_two_entries_keeps_the_rest() {
        let phone = Arc::new(tree().unplugged_at(ZoneCallKind::Remove, 3));

        let (reason, report) = failed(deleted(&phone, &["/d.jpg", "/x"], Vec::new()).result);

        assert_eq!(reason, core_text(OPERATION_ZONE_GONE));
        assert_eq!(report.lines, [unknown("a.jpg")]);
        assert_eq!((report.items_done, report.done), (1, done(&["/d.jpg"])));
        assert_eq!(paths(&phone), ["/x", "/x/c.jpg", "/x/in", "/x/in/a.jpg"]);
        phone.assert_kept();
    }

    #[test]
    fn a_cancel_between_two_entries_keeps_the_rest() {
        let token = CancelToken::new();
        let pressed = token.clone();
        let phone = Arc::new(tree().watching(ZoneCallKind::Remove, 2, move || pressed.cancel()));
        let (sides, questions) = (sides(&[], Arc::clone(&phone)), ScriptedQuestions::new(vec![confirm(&[])]));

        let ran = sides.run_with(&token, &permanently(&["/d.jpg", "/x"]), &questions, |_, _| {});

        let report = cancelled(ran.result);
        assert_eq!(phone.acts(), removed(&["/d.jpg", "/x/in/b.jpg"]));
        // The act under way is finished, its item is not.
        assert_eq!((report.items_done, report.bytes_done), (1, ByteSize::new(6)));
        assert_eq!((report.done, report.lines), (done(&["/d.jpg"]), Vec::new()));
        phone.assert_kept();
    }

    #[test]
    fn a_kept_child_keeps_its_folders_and_goes_on_with_the_next_item() {
        let phone = Arc::new(tree().failing_at(ZoneCallKind::Remove, 2, odd()));

        let report = deleted(&phone, &["/x", "/d.jpg"], Vec::new()).result.unwrap();

        assert_eq!(report.lines, [failed_with(&odd(), "a.jpg", PHONE_NAME)]);
        assert_eq!(phone.acts(), removed(&["/x/in/b.jpg", "/x/in/a.jpg", "/x/c.jpg", "/d.jpg"]));
        assert_eq!(paths(&phone), ["/x", "/x/in", "/x/in/a.jpg"]);
        assert_eq!((report.items_done, report.done), (1, done(&["/d.jpg"])));
        phone.assert_kept();
    }

    #[test]
    fn an_item_that_may_not_go_is_asked_about() {
        let denied = || Arc::new(tree().failing(ZoneCallKind::Remove, ZoneError::PermissionDenied));
        let text = ZoneError::PermissionDenied.text("d.jpg", PHONE_NAME);

        let skipping = denied();
        let report = deleted(&skipping, &["/d.jpg", "/x/c.jpg"], vec![key(AnswerKey::Skip)]).result.unwrap();
        assert_eq!(report.lines, [ReportLine { kind: LineKind::Skipped, text }]);
        assert_eq!(report.done, done(&["/x/c.jpg"]));
        skipping.assert_kept();

        let cancelling = denied();
        let ran = deleted(&cancelling, &["/d.jpg", "/x/c.jpg"], vec![key(AnswerKey::Cancel)]);
        assert_eq!(cancelled(ran.result).items_done, 0);
        assert_eq!(cancelling.acts(), removed(&["/d.jpg"]));
        cancelling.assert_kept();
    }

    #[test]
    fn a_retry_checks_the_item_again() {
        let phone = Arc::new(tree().failing(ZoneCallKind::Remove, ZoneError::PermissionDenied));
        let replies = vec![confirm(&[]), key(AnswerKey::Retry)];
        let questions = Meanwhile::new(replies, 1, || phone.write_over("/d.jpg", file(b"another")));

        let report = sides(&[], Arc::clone(&phone)).run(&permanently(&["/d.jpg"]), &questions).result.unwrap();

        assert_eq!(report.lines, [skipped("d.jpg")]);
        assert_eq!(report.items_done, 0);
        assert!(paths(&phone).contains(&"/d.jpg".to_owned()));
        phone.assert_kept();
    }

    /// The first phone was seen to list the second entry of a file on, after it said of each that it was deleted.
    #[test]
    fn an_item_that_is_listed_on_is_said_and_not_counted() {
        for acts in [LeftoverActs::Refused, LeftoverActs::Done] {
            let two = Arc::new(tree().with_second_entry("/x/in/a.jpg", "A.JPG").with_leftover_acts(acts));
            let report = deleted(&two, &["/x/in/a.jpg", "/x/in/A.JPG"], Vec::new()).result.unwrap();
            assert_eq!(report.lines, [unknown("A.JPG")]);
            assert_eq!((report.items_done, report.bytes_done), (1, ByteSize::new(1)));
            assert_eq!(report.done, done(&["/x/in/a.jpg"]));
            two.assert_kept();

            // So is one that has its name alone, and the next items go on.
            let dead = Arc::new(tree().with_leftover("/dead.jpg", file(b"dead!")).with_leftover_acts(acts));
            let report = deleted(&dead, &["/dead.jpg", "/d.jpg", "/x"], Vec::new()).result.unwrap();
            assert_eq!(report.lines, [unknown("dead.jpg")]);
            assert_eq!((report.items_done, report.bytes_done), (2, ByteSize::new(10)));
            assert_eq!(report.done, done(&["/d.jpg", "/x"]));
            dead.assert_kept();
        }
    }

    /// An app made it right after the delete: it is another item, told by its id.
    #[test]
    fn an_item_made_anew_under_the_name_of_a_deleted_one_is_not_taken_for_it() {
        let phone = Arc::new(tree().adding_before(ZoneCallKind::Children, 1, "/d.jpg", file(b"dddd")));

        let report = deleted(&phone, &["/d.jpg"], Vec::new()).result.unwrap();

        assert_eq!((report.items_done, report.lines, report.done), (1, Vec::new(), done(&["/d.jpg"])));
        assert!(paths(&phone).contains(&"/d.jpg".to_owned()));
        phone.assert_kept();
    }

    #[test]
    fn an_entry_that_is_listed_on_keeps_its_folder() {
        for phone in
            [tree().with_second_entry("/x/in/a.jpg", "A.JPG"), tree().with_leftover("/x/in/dead.jpg", file(b"dead"))]
        {
            let phone = Arc::new(phone);

            let report = deleted(&phone, &["/x"], Vec::new()).result.unwrap();

            assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_KEPT_NEW_ITEMS, "in")]);
            assert_eq!((report.items_done, report.done), (0, Vec::new()));
            assert_eq!(paths(&phone), ["/d.jpg", "/x", "/x/in"]);
            phone.assert_kept();
        }
    }

    /// What was asked after the last act.
    fn asked_after_the_acts(phone: &MemoryZoneFiles) -> Vec<ZoneCall> {
        let mut calls = phone.calls();
        let last = calls.iter().rposition(|call| matches!(call, ZoneCall::Remove(_))).unwrap();
        calls.split_off(last + 1)
    }

    #[test]
    fn what_went_is_looked_at_by_one_listing_whatever_was_chosen() {
        let phone = Arc::new(tree().with_second_entry("/d.jpg", "D.JPG").with_node("/e.jpg", file(b"e")));

        deleted(&phone, &["/d.jpg", "/D.JPG", "/e.jpg", "/x"], Vec::new()).result.unwrap();

        assert_eq!(asked_after_the_acts(&phone), [ZoneCall::Look("/".into()), ZoneCall::Children("/".into())]);
        // Between the first act and the last nothing is asked at all.
        let calls = phone.calls();
        let first = calls.iter().position(|call| matches!(call, ZoneCall::Remove(_))).unwrap();
        assert_eq!(calls[first..calls.len() - 2], phone.acts()[..]);
        phone.assert_kept();
    }

    #[test]
    fn nothing_is_listed_again_when_nothing_went() {
        let phone = Arc::new(tree().failing(ZoneCallKind::Remove, odd()));
        deleted(&phone, &["/d.jpg"], Vec::new()).result.unwrap();
        assert_eq!(asked_after_the_acts(&phone), []);
        phone.assert_kept();
    }

    #[test]
    fn a_cancel_leaves_the_look_out_and_the_items_count_by_their_answers() {
        // Pressed in the last act, and while the folder is listed.
        for (kind, asked) in [(ZoneCallKind::Remove, 0), (ZoneCallKind::Children, 2)] {
            let token = CancelToken::new();
            let pressed = token.clone();
            let phone = tree().with_leftover("/dead.jpg", file(b"dead"));
            let phone = Arc::new(phone.watching(kind, 1, move || pressed.cancel()));
            let sides = sides(&[], Arc::clone(&phone));
            let questions = ScriptedQuestions::new(vec![confirm(&[])]);

            let report = sides.run_with(&token, &permanently(&["/dead.jpg"]), &questions, |_, _| {}).result.unwrap();

            assert_eq!((report.items_done, report.lines), (1, Vec::new()), "{kind:?}");
            assert_eq!(asked_after_the_acts(&phone).len(), asked, "{kind:?}");
            phone.assert_kept();
        }
    }

    #[test]
    fn a_zone_lost_in_the_look_ends_the_run_and_what_was_answered_as_done_stays_counted() {
        let silent = Text::new(SourceError::Silent.text());
        for (phone, expected) in [
            (tree().unplugged_at(ZoneCallKind::Children, 1), core_text(OPERATION_ZONE_GONE)),
            (tree().losing_the_answer(ZoneCallKind::Children, 1), silent),
            // The plan looked at each of the two items.
            (tree().unplugged_at(ZoneCallKind::Look, 3), core_text(OPERATION_ZONE_GONE)),
        ] {
            let phone = Arc::new(phone);

            let (reason, report) = failed(deleted(&phone, &["/d.jpg", "/x/c.jpg"], Vec::new()).result);

            assert_eq!(reason, expected);
            assert_eq!((report.items_done, report.bytes_done, report.lines), (2, ByteSize::new(7), Vec::new()));
            assert_eq!(report.done, done(&["/d.jpg", "/x/c.jpg"]));
            phone.assert_kept();
        }
    }

    #[test]
    fn a_folder_that_cannot_be_listed_again_is_said() {
        for kind in [ZoneCallKind::Children, ZoneCallKind::Look] {
            let nth = if kind == ZoneCallKind::Look { 2 } else { 1 };
            let phone = Arc::new(tree().failing_at(kind, nth, odd()));

            let report = deleted(&phone, &["/x/c.jpg"], Vec::new()).result.unwrap();

            let text = of_the_phone(REPORT_NOT_LOOKED_AGAIN).with("name", TextArg::Text("x".to_owned()));
            assert_eq!(report.lines, [ReportLine { kind: LineKind::Failed, text }], "{kind:?}");
            assert_eq!((report.items_done, report.done), (1, done(&["/x/c.jpg"])));
            phone.assert_kept();
        }
    }

    #[test]
    fn each_item_that_fails_is_counted_once() {
        // Two entries refused, each one line.
        let refused = tree().failing(ZoneCallKind::Remove, odd()).failing(ZoneCallKind::Remove, odd());
        // Two that are listed on after their delete.
        let acts = LeftoverActs::Done;
        let on = tree().with_leftover("/x/e", file(b"e")).with_leftover("/x/f", file(b"f")).with_leftover_acts(acts);
        // One that is refused, then their folder, which cannot be looked at again.
        let unseen = tree().failing_at(ZoneCallKind::Remove, 2, odd()).failing_at(ZoneCallKind::Children, 1, odd());
        for (phone, items) in
            [(refused, ["/d.jpg", "/x/c.jpg"]), (on, ["/x/e", "/x/f"]), (unseen, ["/x/c.jpg", "/d.jpg"])]
        {
            let phone = Arc::new(phone);
            let report = deleted(&phone, &items, Vec::new()).result.unwrap();
            let kinds: Vec<LineKind> = report.lines.iter().map(|line| line.kind).collect();
            assert_eq!((kinds, report.failed_again), (vec![LineKind::Failed; 2], 0), "{items:?}");
            phone.assert_kept();
        }
    }

    #[test]
    fn an_item_chosen_twice_goes_once() {
        let phone = Arc::new(tree());

        let report = deleted(&phone, &["/d.jpg", "/d.jpg"], Vec::new()).result.unwrap();

        assert_eq!(report.lines, [skipped("d.jpg")]);
        assert_eq!((report.items_done, report.bytes_done), (1, ByteSize::new(4)));
        assert_eq!(paths(&phone), ["/x", "/x/c.jpg", "/x/in", "/x/in/a.jpg", "/x/in/b.jpg"]);
        phone.assert_kept();
    }

    #[test]
    fn a_folder_chosen_with_something_in_it_takes_nothing_else() {
        for (items, lines, gone) in [
            (["/x/in", "/x/in/a.jpg"], vec![skipped("a.jpg")], done(&["/x/in"])),
            // The folder's walk named the file, which went before its turn.
            (["/x/in/a.jpg", "/x/in"], vec![skipped("a.jpg")], done(&["/x/in/a.jpg"])),
        ] {
            let phone = Arc::new(tree());

            let report = deleted(&phone, &items, Vec::new()).result.unwrap();

            assert_eq!((report.lines, report.done), (lines, gone), "{items:?}");
            for kept in ["/d.jpg", "/x", "/x/c.jpg"] {
                assert!(paths(&phone).contains(&kept.to_owned()), "{items:?}: {kept}");
            }
            phone.assert_kept();
        }
    }

    #[test]
    fn a_cancel_at_the_retry_sends_nothing_more() {
        let phone = Arc::new(tree().failing(ZoneCallKind::Remove, ZoneError::PermissionDenied));
        let token = CancelToken::new();
        let questions = Meanwhile::new(vec![confirm(&[]), key(AnswerKey::Retry)], 1, || token.cancel());
        let sides = sides(&[], Arc::clone(&phone));

        let ran = sides.run_with(&token, &permanently(&["/d.jpg"]), &questions, |_, _| {});

        assert_eq!(cancelled(ran.result).items_done, 0);
        assert_eq!(phone.acts(), removed(&["/d.jpg"]));
        phone.assert_kept();
    }

    #[test]
    fn an_item_that_shares_its_file_is_said_in_the_question() {
        let two = || tree().with_second_entry("/d.jpg", "D.JPG");
        assert_eq!(notes(two(), &["/d.jpg", "/x"]), [one_file_note("d.jpg", "D.JPG", PHONE_NAME)]);
        assert_eq!(notes(two(), &["/D.JPG"]), [one_file_note("D.JPG", "d.jpg", PHONE_NAME)]);
        assert_eq!(notes(two(), &["/d.jpg", "/D.JPG"]), []);
        assert_eq!(notes(two(), &["/x"]), []);

        // Both go with their folder.
        assert_eq!(notes(tree().with_second_entry("/x/c.jpg", "C.JPG"), &["/x"]), []);

        let three = two().with_second_entry("/d.jpg", "D.jpg");
        assert_eq!(
            notes(three, &["/d.jpg", "/D.JPG"]),
            [one_file_note("d.jpg", "D.jpg", PHONE_NAME), one_file_note("D.JPG", "D.jpg", PHONE_NAME)]
        );

        let twins = || tree().with_twin("/d.jpg", "d (2).jpg", file(b"twin"));
        assert_eq!(notes(twins(), &["/d.jpg"]), [one_file_note("d.jpg", "d (2).jpg", PHONE_NAME)]);
        assert_eq!(notes(twins(), &["/d.jpg", "/d (2).jpg"]), []);
    }
}

mod positive {
    use super::*;

    #[test]
    fn removes_a_tree_children_first() {
        let phone = Arc::new(tree());

        let report = deleted(&phone, &["/x"], Vec::new()).result.unwrap();

        // Each entry once, and a folder after all that was in it.
        assert_eq!(phone.acts(), removed(&["/x/in/b.jpg", "/x/in/a.jpg", "/x/in", "/x/c.jpg", "/x"]));
        assert_eq!(paths(&phone), ["/d.jpg"]);
        assert_eq!((report.lines, report.bytes_done), (Vec::new(), ByteSize::new(6)));
        phone.assert_kept();
    }

    #[test]
    fn names_each_item_removed_whole() {
        let phone = Arc::new(tree());

        let ran = deleted(&phone, &["/d.jpg", "/x/in"], Vec::new());

        let report = ran.result.unwrap();
        assert_eq!((report.items_done, report.done), (2, done(&["/d.jpg", "/x/in"])));
        assert_eq!(paths(&phone), ["/x", "/x/c.jpg"]);
        // Each entry is told as it goes.
        let acting = ran.progress.iter().filter(|told| told.phase == Phase::Acting);
        let current: Vec<_> = acting.map(|told| told.current.as_deref().unwrap()).collect();
        assert_eq!(current, ["d.jpg", "b.jpg", "a.jpg", "in"]);
        phone.assert_kept();
    }

    #[test]
    fn the_question_names_the_items_and_their_size() {
        let (sides, questions) = (sides(&[], tree()), ScriptedQuestions::new(Vec::new()));

        cancelled(sides.run(&permanently(&["/x", "/d.jpg"]), &questions).result);

        let names = vec!["x".to_owned(), "d.jpg".to_owned()];
        let expected = delete_question(DeleteMode::Permanent, 2, Some(ByteSize::new(10)), names);
        assert_eq!(questions.questions(), [expected]);
        sides.nothing_changed();
    }

    #[test]
    fn one_of_two_twins_goes_and_the_other_stays() {
        let phone = Arc::new(tree().with_twin("/d.jpg", "d (2).jpg", file(b"twin")));

        let report = deleted(&phone, &["/d.jpg"], Vec::new()).result.unwrap();

        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        let left = phone.look("/d (2).jpg".as_ref(), &CancelToken::new()).unwrap().unwrap();
        assert_eq!((left.kind, left.size), (EntryKind::File, ByteSize::new(4)));
        phone.assert_kept();
    }

    #[test]
    fn a_retry_removes_the_item() {
        let phone = Arc::new(tree().failing(ZoneCallKind::Remove, ZoneError::PermissionDenied));

        let report = deleted(&phone, &["/d.jpg"], vec![key(AnswerKey::Retry)]).result.unwrap();

        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert_eq!(phone.acts(), removed(&["/d.jpg", "/d.jpg"]));
        phone.assert_kept();
    }

    #[test]
    fn a_delete_of_nothing_is_done() {
        let (sides, questions) = (sides(&[], tree()), ScriptedQuestions::new(Vec::new()));
        assert_eq!(sides.run(&permanently(&[]), &questions).result, Ok(commander_core::OperationReport::default()));
        assert_eq!(questions.questions(), []);
        sides.nothing_changed();
    }
}
