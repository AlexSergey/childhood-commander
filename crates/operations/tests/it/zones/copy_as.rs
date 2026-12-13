//! A copy of one item under another name in its own folder, on a phone that copies within itself: the name asked like
//! that of a rename, then the copy, whose name is never a conflict.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_core::{
    AnswerKey, ByteSize, CancelToken, CopyOptions, Destination, EntryKind, LineKind, NameProblem, NamePurpose, NameSet,
    OPERATION_REFUSED_NO_COPY_WITHIN, Operation, OperationReport, QuestionBody, REPORT_LEFT_UNFINISHED,
    REPORT_SKIPPED_CHANGED, TextArg, ZoneError, ZoneFiles, name_question, no_dates_note,
};
use commander_testing::{
    LeftBehind, LeftoverActs, MemoryNode, MemoryZoneFiles, ScriptedQuestions, ZoneCall, ZoneCallKind, rename_item,
};

use super::copy_within::{copying, undated, within};
use super::make::{name, names, of_the_phone, refused_unasked};
use super::move_within::{NEW, OLDER, S, changed, empty, gone, holds, of_the_phone as line_of_the_phone};
use super::support::{PHONE_NAME, failed, failed_with, file, on_phone, problems, sides};
use super::to_phone::{bytes_at, odd, removed, rename};
use crate::copying::{cancelled, key, line};
use crate::support::{Meanwhile, Ran};

const NAMED: &str = "/A/b.jpg";
const HIDDEN: &str = "/A/.b.jpg.ccpart-1-1";

/// A phone that copies within itself, with `S`.
fn one(renames: bool) -> MemoryZoneFiles {
    copying(empty(renames)).with_node(S, file(NEW))
}

fn copy_as(item: &str) -> Operation {
    let path = Path::new(item);
    let folder = on_phone(path.parent().unwrap().to_str().unwrap());
    let to = Destination::As { folder, name: path.file_name().unwrap().to_owned() };
    Operation::Copy { items: vec![on_phone(item)], to, options: CopyOptions::default() }
}

/// `item` copied, its name answered with each of `given` in turn.
#[track_caller]
fn copied(zone: &Arc<MemoryZoneFiles>, item: &str, given: &[&str]) -> Ran {
    let questions = names(given);
    let ran = sides(&[], Arc::clone(zone)).run(&copy_as(item), &questions);
    assert_eq!((questions.questions().len(), questions.refused()), (given.len(), Vec::new()), "{:?}", ran.result);
    zone.assert_kept();
    ran
}

#[track_caller]
fn done(ran: Ran, item: &str, to: &str) {
    let report = ran.result.unwrap();
    assert_eq!((report.items_done, report.done), (1, vec![PathBuf::from(item)]));
    assert_eq!(report.land_on, Some(to.into()));
}

mod negative {
    use super::*;

    #[test]
    fn a_copy_that_cannot_be_is_refused_before_the_question() {
        for renames in [true, false] {
            let zone = one(renames).with_facts(|facts| (facts.moves, facts.copies_within) = (true, false));
            let reason = refused_unasked(&sides(&[], zone), &copy_as(S));
            assert_eq!(reason, of_the_phone(OPERATION_REFUSED_NO_COPY_WITHIN));
        }
    }

    #[test]
    fn a_phone_that_may_not_be_changed_is_not_asked() {
        let sides = sides(&[], one(true)).read_only();
        refused_unasked(&sides, &copy_as(S));
        assert_eq!(sides.phone.calls(), []);
    }

    #[test]
    fn cancel_and_its_own_name_copy_nothing() {
        let zone = Arc::new(one(true));
        let questions = ScriptedQuestions::new(vec![key(AnswerKey::Cancel)]);
        let ran = sides(&[], Arc::clone(&zone)).run(&copy_as(S), &questions);
        assert_eq!(cancelled(ran.result), OperationReport::default());
        assert_eq!(copied(&zone, S, &["a.jpg"]).result, Ok(OperationReport::default()));
        assert_eq!(zone.acts(), []);
    }

    #[test]
    fn an_item_found_under_another_path_is_skipped_and_nothing_is_asked() {
        let zone = Arc::new(one(true).ignoring_case());
        let report = copied(&zone, "/A/A.JPG", &[]).result.unwrap();
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "A.JPG")]);
        assert_eq!(zone.acts(), []);
    }

    #[test]
    fn an_item_changed_in_the_question_is_not_copied() {
        for renames in [true, false] {
            let zone = Arc::new(one(renames));
            let other = Arc::clone(&zone);
            let questions = Meanwhile::new(vec![name("b.jpg")], 0, move || other.write_over(S, file(b"another")));
            let report = sides(&[], Arc::clone(&zone)).run(&copy_as(S), &questions).result.unwrap();
            assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "a.jpg")]);
            assert_eq!((report.land_on, zone.acts()), (None, Vec::new()));
        }
    }

    #[test]
    fn a_name_that_is_there_or_that_the_phone_refuses_is_asked_again() {
        for renames in [true, false] {
            let zone = one(renames).ignoring_case().with_node(NAMED, file(OLDER));
            let zone = Arc::new(zone.with_facts(|facts| facts.limits.name_max = 25));
            let sides = sides(&[], Arc::clone(&zone));
            let long = "x".repeat(26);
            let other = Arc::clone(&zone);
            // A name that comes while the question waits: what is listed already the field refuses itself.
            let late = move || other.write_over("/A/C.jpg", file(b"his"));
            let questions = Meanwhile::new([&*long, "c.jpg", "d.jpg"].map(name).to_vec(), 1, late);

            let ran = sides.run(&copy_as(S), &questions);

            done(ran, S, "d.jpg");
            let asked = questions.questions();
            let taken = |names: &[&str]| NameSet::new(names.iter().map(|name| (*name).to_owned()));
            assert_eq!(
                asked[0],
                name_question(NamePurpose::CopyAs, "a.jpg", EntryKind::File, taken(&["b.jpg"]))
                    .with_form_notes(vec![no_dates_note(PHONE_NAME)])
            );
            assert_eq!(problems(&asked[1]).len(), 1);
            let text = NameProblem::Taken.text("c.jpg");
            assert_eq!(problems(&asked[2]), [format!("name: {}", text.key().as_str())]);
            holds(&zone, "/A/C.jpg", b"his");
            holds(&zone, NAMED, OLDER);
        }
    }

    #[test]
    fn a_new_name_taken_meanwhile_is_asked_again() {
        // As the phone makes the copy, and as the copy gets its name: never a conflict, and no part of it stays.
        for (renames, kind) in
            [(true, ZoneCallKind::Rename), (true, ZoneCallKind::CopyWithin), (false, ZoneCallKind::CopyWithin)]
        {
            let zone = Arc::new(one(renames).adding_before(kind, 1, NAMED, file(b"his")));

            done(copied(&zone, S, &["b.jpg", "c.jpg"]), S, "c.jpg");

            holds(&zone, NAMED, b"his");
            holds(&zone, "/A/c.jpg", NEW);
            holds(&zone, S, NEW);
            assert_eq!(zone.files().len(), 5, "{:?}", zone.files());
        }
    }

    #[test]
    fn a_folder_whose_new_name_is_taken_meanwhile_is_asked_again() {
        let zone = copying(empty(true)).with_node("/A/trip/x", file(b"x"));
        let zone = Arc::new(zone.adding_before(ZoneCallKind::MakeFolder, 1, "/A/two/his", file(b"his")));
        done(copied(&zone, "/A/trip", &["two", "three"]), "/A/trip", "three");
        assert_eq!(bytes_at(&zone, "/A/two/x"), None, "nothing is merged into it");
        holds(&zone, "/A/three/x", b"x");
    }

    #[test]
    fn an_item_whose_folder_got_another_case_of_its_name_is_not_asked_about_itself() {
        let zone = Arc::new(one(true).ignoring_case());
        let other = Arc::clone(&zone);
        let questions = Meanwhile::new(vec![name("b.jpg")], 0, move || {
            other.write_over(NAMED, file(b"his"));
            let folder = other.look(Path::new("/A"), &CancelToken::new()).unwrap().unwrap();
            rename_item(&*other, &folder, "a".as_ref()).unwrap();
        });
        let report = sides(&[], Arc::clone(&zone)).run(&copy_as(S), &questions).result.unwrap();
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "a.jpg")]);
        holds(&zone, "/a/a.jpg", NEW);
        holds(&zone, "/a/b.jpg", b"his");
    }

    #[test]
    fn a_part_that_may_stay_is_said_also_when_the_name_is_asked_again() {
        let zone = one(true).adding_before(ZoneCallKind::Rename, 1, NAMED, file(b"his"));
        let zone = Arc::new(zone.failing(ZoneCallKind::Remove, odd()));
        let ran = copied(&zone, S, &["b.jpg", "c.jpg"]);
        let mut left = line_of_the_phone(LineKind::Failed, REPORT_LEFT_UNFINISHED, "a.jpg");
        left.text = left.text.with("left", TextArg::Path(HIDDEN.to_owned()));
        assert_eq!(ran.result.as_ref().unwrap().lines, [left, undated("a.jpg")]);
        done(ran, S, "c.jpg");
    }

    #[test]
    fn a_phone_lost_as_the_part_is_removed_asks_no_other_name() {
        let zone = one(true).adding_before(ZoneCallKind::Rename, 1, NAMED, file(b"his"));
        let zone = Arc::new(zone.unplugged_at(ZoneCallKind::Remove, 1));
        let (reason, report) = failed(copied(&zone, S, &["b.jpg"]).result);
        assert_eq!((reason, report.items_done, report.land_on), (gone(), 0, None));
        holds(&zone, S, NEW);
        holds(&zone, NAMED, b"his");
    }

    #[test]
    fn what_the_phone_does_not_take_is_left_out_and_said() {
        let zone = copying(empty(true)).with_node("/A/trip/x", file(b"x")).with_node("/A/trip/large", file(b"large"));
        let zone = Arc::new(zone.with_facts(|facts| facts.limits.max_file_size = Some(ByteSize::new(2))));
        let report = copied(&zone, "/A/trip", &["two"]).result.unwrap();
        let kinds: Vec<LineKind> = report.lines.iter().map(|line| line.kind).collect();
        assert_eq!(kinds, [LineKind::KeptPartly, LineKind::Refused]);
        assert_eq!(bytes_at(&zone, "/A/two/large"), None);
        holds(&zone, "/A/two/x", b"x");
    }

    #[test]
    fn a_copy_that_is_there_in_part_says_so() {
        // A child that is skipped, and one that the phone does not take.
        let trip = || copying(empty(true)).with_node("/A/trip/x", file(b"x")).with_node("/A/trip/y", file(b"y"));
        let zone = Arc::new(trip().failing_at(ZoneCallKind::CopyWithin, 1, odd()));
        let questions = ScriptedQuestions::new(vec![name("two"), key(AnswerKey::Skip)]);
        let report = sides(&[], Arc::clone(&zone)).run(&copy_as("/A/trip"), &questions).result.unwrap();
        assert_eq!((report.items_done, report.partly, &report.land_on), (0, true, &None));
        holds(&zone, "/A/two/y", b"y");

        let zone = trip().with_node("/A/trip/large", file(b"large"));
        let zone = Arc::new(zone.with_facts(|facts| facts.limits.max_file_size = Some(ByteSize::new(2))));
        let report = copied(&zone, "/A/trip", &["two"]).result.unwrap();
        assert_eq!((report.items_done, report.partly), (1, true));

        // It may be there: the phone called the rename done, and it is at neither name for sure.
        let zone = Arc::new(one(true).changing_the_list_alone(ZoneCallKind::Rename, 1));
        let report = copied(&zone, S, &["b.jpg"]).result.unwrap();
        assert_eq!((report.items_done, report.partly), (0, true), "{:?}", report.lines);
    }

    #[test]
    fn a_copy_of_nothing_is_not_there_in_part() {
        let zone = Arc::new(one(true).failing(ZoneCallKind::CopyWithin, odd()));
        let questions = ScriptedQuestions::new(vec![name("b.jpg"), key(AnswerKey::Skip)]);
        let report = sides(&[], Arc::clone(&zone)).run(&copy_as(S), &questions).result.unwrap();
        assert_eq!((report.items_done, report.partly, report.lines.len()), (0, false, 1));
        assert!(!zone.files().contains_key(Path::new(NAMED)));
    }

    #[test]
    fn a_source_without_its_file_makes_nothing() {
        for (renames, acts) in [(true, LeftoverActs::Done), (false, LeftoverActs::Done)] {
            let zone = copying(empty(renames)).with_leftover(S, file(NEW)).with_leftover_acts(acts);
            let zone = Arc::new(zone);
            let report = copied(&zone, S, &["b.jpg"]).result.unwrap();
            assert_eq!((report.lines, report.land_on), (vec![changed("a.jpg")], None));
            assert_eq!(zone.acts(), []);
        }
    }

    #[test]
    fn an_unplug_names_the_part_and_lands_nowhere() {
        for renames in [true, false] {
            let zone = Arc::new(one(renames).stopping_after(2, ZoneError::Gone, LeftBehind::Unknown));
            let (reason, report) = failed(copied(&zone, S, &["b.jpg"]).result);
            let part = if renames { HIDDEN } else { NAMED };
            let mut left = line_of_the_phone(LineKind::Failed, REPORT_LEFT_UNFINISHED, "a.jpg");
            left.text = left.text.with("left", TextArg::Path(part.to_owned()));
            assert_eq!((reason, &report.land_on, report.items_done), (gone(), &None, 0));
            assert_eq!(report.lines, [left, failed_with(&ZoneError::Gone, "a.jpg", PHONE_NAME)]);
            holds(&zone, S, NEW);
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_question_says_that_the_date_is_lost() {
        let questions = ScriptedQuestions::new(vec![key(AnswerKey::Cancel)]);
        sides(&[], one(true)).run(&copy_as(S), &questions).result.unwrap_err();
        let notes = vec![no_dates_note(PHONE_NAME)];
        assert_eq!(questions.questions()[0].body(), &QuestionBody::Notes { notes });
    }

    #[test]
    fn copies_a_file_under_a_new_name() {
        for (renames, acts) in [(true, vec![within(S, HIDDEN), rename(HIDDEN, NAMED)]), (false, vec![within(S, NAMED)])]
        {
            let zone = Arc::new(one(renames));
            let ran = copied(&zone, S, &["b.jpg"]);
            assert_eq!(ran.result.as_ref().unwrap().lines, [undated("a.jpg")]);
            done(ran, S, "b.jpg");
            assert_eq!(zone.acts(), acts);
            holds(&zone, S, NEW);
            holds(&zone, NAMED, NEW);
        }
    }

    #[test]
    fn copies_a_folder_under_a_new_name() {
        for renames in [true, false] {
            let zone = copying(empty(renames)).with_node("/A/trip/in/x", file(b"x"));
            let zone = Arc::new(zone.with_node("/A/trip/none", MemoryNode::Folder));
            done(copied(&zone, "/A/trip", &["two"]), "/A/trip", "two");
            holds(&zone, "/A/two/in/x", b"x");
            holds(&zone, "/A/trip/in/x", b"x");
            assert!(zone.files().contains_key(Path::new("/A/two/none")));
            assert_eq!(zone.acts()[0], ZoneCall::MakeFolder("/A/two".into()));
            assert!(!zone.acts().iter().any(|act| matches!(act, ZoneCall::WriteNew { .. } | ZoneCall::Remove(_))));
            assert!(!zone.acts().contains(&removed("/A/trip")));
        }
    }
}
