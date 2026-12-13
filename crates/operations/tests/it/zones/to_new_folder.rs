//! A move into a new folder where a phone is one of the sides: the name asked with the items named, the folder made,
//! then the items moved into it by their route. Nothing is made for a move that cannot be.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_core::{
    AnswerKey, ByteSize, LineKind, Location, NameProblem, NameSet, OPERATION_REFUSED_INTO_ITSELF,
    OPERATION_REFUSED_NO_COPY_WITHIN, Operation, OperationError, OperationReport, Question, QuestionBody, QuestionId,
    REPORT_FAILED_CHANGED, REPORT_ONE_FILE_TAKEN, REPORT_REFUSED_LINK, REPORT_SKIPPED_CHANGED, ReportLine, Text,
    TextArg, ZoneError, first_one_file_note, into_new_folder_question, no_dates_note, one_file_note, space_note,
};
use commander_testing::{MemoryNode, MemoryZoneFiles, Node, ScriptedQuestions, ZoneCall, ZoneCallKind};

use super::copy_within::{copying, undated, within};
use super::make::{name, names, of_the_phone, refused_unasked};
use super::move_within::{NEW, S, beside, changing, either, empty, gone, holds, move_to, phone, skipped, stays, take};
use super::support::{PHONE_NAME, Sides, failed, file, on_phone, problems, sides};
use super::to_phone::{bytes_at, odd, removed};
use crate::copying::{cancelled, key, line};
use crate::support::{Meanwhile, Ran};

/// The folder that is made, and `S` in it.
const NEW_FOLDER: &str = "/A/new";
const THERE: &str = "/A/new/a.jpg";

fn into_new(items: Vec<Location>, parent: Location) -> Operation {
    Operation::MoveToNewFolder { items, parent, name: "New folder".to_owned() }
}

/// The phone's `items` into a new folder of `/A`.
fn on_the_phone(items: &[&str]) -> Operation {
    into_new(items.iter().map(|item| on_phone(item)).collect(), on_phone("/A"))
}

/// `items` moved into the new folder `new`, the only question.
#[track_caller]
fn moved(zone: &Arc<MemoryZoneFiles>, items: &[&str]) -> (Ran, Question) {
    let questions = names(&["new"]);
    let ran = sides(&[], Arc::clone(zone)).run(&on_the_phone(items), &questions);
    let mut asked = questions.questions();
    assert_eq!((asked.len(), questions.refused()), (1, Vec::new()), "{:?}", ran.result);
    zone.assert_kept();
    (ran, asked.remove(0))
}

fn made() -> ZoneCall {
    ZoneCall::MakeFolder(NEW_FOLDER.into())
}

/// The lines above the field.
fn notes(question: &Question) -> Vec<Text> {
    match question.body() {
        QuestionBody::Notes { notes } => notes.clone(),
        _ => Vec::new(),
    }
}

fn danger(question: &Question) -> Option<Text> {
    question.view(QuestionId::new(1)).danger
}

mod negative {
    use super::*;

    #[test]
    fn a_move_that_cannot_be_makes_no_folder() {
        let zone = phone(true).with_facts(|facts| facts.moves = false);
        let reason = refused_unasked(&sides(&[], zone), &on_the_phone(&[S]));
        assert_eq!(reason, of_the_phone(OPERATION_REFUSED_NO_COPY_WITHIN));

        // A folder into one that would be made in itself.
        let itself = into_new(vec![on_phone("/A")], on_phone("/A/in"));
        let reason = refused_unasked(&sides(&[], phone(true).with_node("/A/in/x", file(b"x"))), &itself);
        assert_eq!(reason, line(LineKind::Failed, OPERATION_REFUSED_INTO_ITSELF, "A").text);
    }

    #[test]
    fn a_phone_that_may_not_be_changed_is_not_asked() {
        let sides = sides(&[Node::Folder("dst")], phone(true)).read_only();
        refused_unasked(&sides, &on_the_phone(&[S]));
        // Its items would go.
        refused_unasked(&sides, &into_new(vec![on_phone(S)], sides.sandbox.at("dst")));
        assert_eq!(sides.phone.calls(), []);
    }

    #[test]
    fn cancel_makes_and_moves_nothing() {
        let sides = sides(&[], phone(true));
        let questions = ScriptedQuestions::new(vec![key(AnswerKey::Cancel)]);
        let ran = sides.run(&on_the_phone(&[S]), &questions);
        assert_eq!(cancelled(ran.result), OperationReport::default());
        sides.the_phone_is_untouched();
    }

    #[test]
    fn items_that_are_not_the_ones_shown_are_not_in_the_question_and_make_no_folder() {
        let zone = Arc::new(phone(true).ignoring_case());
        let questions = names(&[]);
        let ran = sides(&[], Arc::clone(&zone)).run(&on_the_phone(&["/A/A.JPG"]), &questions);
        let not_shown = line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "A.JPG");
        assert_eq!(ran.result.unwrap().lines, std::slice::from_ref(&not_shown));
        assert_eq!((questions.questions(), zone.acts()), (Vec::new(), Vec::new()));

        let zone = Arc::new(phone(true).ignoring_case().with_node("/A/b.jpg", file(b"b")));
        let (ran, asked) = moved(&zone, &["/A/A.JPG", "/A/b.jpg"]);
        assert!(!format!("{asked:?}").contains("A.JPG"), "{asked:?}");
        let report = ran.result.unwrap();
        assert_eq!((report.items_done, report.lines), (1, vec![not_shown]));
    }

    #[test]
    fn a_name_taken_meanwhile_is_asked_again() {
        let zone = Arc::new(phone(true).adding_before(ZoneCallKind::MakeFolder, 1, "/A/new/his", file(b"his")));
        let questions = names(&["new", "newer"]);
        let ran = sides(&[], Arc::clone(&zone)).run(&on_the_phone(&[S]), &questions);
        let report = ran.result.unwrap();
        assert_eq!((report.items_done, report.land_on), (1, Some("newer".into())));
        let asked = questions.questions();
        let text = NameProblem::Taken.text("new");
        assert_eq!(problems(&asked[1]), [format!("name: {}", text.key().as_str())]);
        assert!(asked[1].view(QuestionId::new(1)).message.is_some(), "the items are named again");
        assert_eq!(bytes_at(&zone, THERE), None);
        holds(&zone, "/A/newer/a.jpg", NEW);
        zone.assert_kept();
    }

    #[test]
    fn a_refusal_after_the_folder_ends_failed_with_its_report() {
        // The run asks for the phone, the folder's token does, the first item's two do; the second item's is refused.
        let zone = || Arc::new(phone(true).with_node("/A/b.jpg", file(b"b")));
        let mut ended = Vec::new();
        for times in 1..10 {
            let zone = zone();
            let sides = sides(&[], Arc::clone(&zone)).changeable_for(times);
            match sides.run(&on_the_phone(&[S, "/A/b.jpg"]), &names(&["new"])).result {
                Err(OperationError::Refused { .. }) => assert_eq!(zone.acts(), [], "{times}"),
                result => {
                    let has_folder = zone.acts().contains(&made());
                    assert!(has_folder, "{times}: {result:?}");
                    if let Err(OperationError::Failed { report, .. }) = result {
                        assert_eq!(report.land_on, Some("new".into()), "{times}");
                        assert_eq!(report.items_done == 1, bytes_at(&zone, THERE).is_some());
                        ended.push(report.items_done);
                    } else {
                        assert_eq!(result.unwrap().items_done, 2);
                    }
                }
            }
        }
        assert!(ended.contains(&0) && ended.contains(&1), "{ended:?}");
    }

    #[test]
    fn an_unplug_after_the_folder_keeps_it_and_what_was_moved() {
        let zone = Arc::new(phone(true).with_node("/A/b.jpg", file(b"b")).unplugged_at(ZoneCallKind::MoveTo, 2));
        let (reason, report) = failed(moved(&zone, &[S, "/A/b.jpg"]).0.result);
        assert_eq!((reason, report.items_done, report.land_on), (gone(), 1, Some("new".into())));
        assert_eq!(report.lines, [either("b.jpg", "/A/b.jpg", "/A/new/b.jpg")]);
        holds(&zone, THERE, NEW);
    }

    #[test]
    fn a_folder_that_the_phone_did_not_make_gets_nothing() {
        let zone = Arc::new(phone(true).losing_the_answer(ZoneCallKind::MakeFolder, 1));
        let (_, report) = failed(moved(&zone, &[S]).0.result);
        assert_eq!((report.items_done, &report.land_on), (0, &None));
        assert_eq!(zone.acts(), [made()]);
        holds(&zone, S, NEW);
    }

    #[test]
    fn a_folder_that_is_another_by_the_time_of_the_move_gets_nothing() {
        let zone = changing(ZoneCallKind::MoveTo, 1, phone(true), |zone| {
            take(zone, NEW_FOLDER);
            zone.write_over("/A/new/his", file(b"his"));
        });
        let report = moved(&zone, &[S]).0.result.unwrap();
        assert_eq!(report.lines, [line(LineKind::Failed, REPORT_FAILED_CHANGED, "a.jpg")]);
        stays(&zone, &report);
    }

    #[test]
    fn a_move_in_the_list_alone_is_not_counted_and_not_asked_about() {
        for renames in [true, false] {
            let zone = Arc::new(phone(renames).changing_the_list_alone(ZoneCallKind::MoveTo, 1));
            let report = moved(&zone, &[S]).0.result.unwrap();
            let changed = line(LineKind::Failed, REPORT_FAILED_CHANGED, "a.jpg");
            assert_eq!(report.lines, [either("a.jpg", S, THERE), changed]);
            assert_eq!(report.land_on, Some("new".into()));
            stays(&zone, &report);
        }
    }

    #[test]
    fn a_folder_that_lists_nothing_in_its_new_place_is_not_counted() {
        // All it holds is a folder: no byte tells that it came without it.
        for renames in [true, false] {
            let zone = empty(renames).with_node("/A/trip/none", MemoryNode::Folder);
            let zone = changing(ZoneCallKind::MoveTo, 1, zone, |zone| take(zone, "/A/trip/none"));
            let report = moved(&zone, &["/A/trip"]).0.result.unwrap();
            let changed = line(LineKind::Failed, REPORT_FAILED_CHANGED, "trip");
            assert_eq!(report.lines, [either("trip", "/A/trip", "/A/new/trip"), changed]);
            assert_eq!(report.items_done, 0);
        }
    }

    #[test]
    fn one_of_two_entries_moved_alone_is_said_as_the_danger() {
        let zone = Arc::new(phone(true).with_second_entry(S, "A.JPG"));
        let (ran, asked) = moved(&zone, &[S]);
        assert_eq!(danger(&asked), Some(one_file_note("a.jpg", "A.JPG", PHONE_NAME)));
        let taken = beside(LineKind::Note, REPORT_ONE_FILE_TAKEN, "a.jpg", "A.JPG");
        assert_eq!(ran.result.unwrap().lines, [taken]);

        // Both of them: nothing else is taken.
        let zone = Arc::new(phone(true).with_second_entry(S, "A.JPG"));
        let questions = ScriptedQuestions::new(vec![name("new"), key(AnswerKey::Skip)]);
        sides(&[], zone).run(&on_the_phone(&[S, "/A/A.JPG"]), &questions).result.unwrap();
        assert_eq!(danger(&questions.questions()[0]), None);
    }

    #[test]
    fn of_several_such_items_the_first_is_named_and_the_others_counted() {
        let zone = phone(true).with_node("/A/b.jpg", file(b"b")).with_second_entry(S, "A.JPG");
        let zone = Arc::new(zone.with_second_entry("/A/b.jpg", "B.JPG"));
        let (_, asked) = moved(&zone, &[S, "/A/b.jpg"]);
        assert_eq!(danger(&asked), Some(first_one_file_note("a.jpg", "A.JPG", PHONE_NAME, 1)));
    }

    #[test]
    fn the_lost_dates_and_the_short_room_are_said_before() {
        let zone = copying(phone(true)).with_facts(|facts| facts.free = Some(ByteSize::new(2)));
        let questions = ScriptedQuestions::new(vec![key(AnswerKey::Cancel)]);
        sides(&[], zone).run(&on_the_phone(&[S]), &questions).result.unwrap_err();
        let room = space_note(ByteSize::new(3), ByteSize::new(2));
        assert_eq!(notes(&questions.questions()[0]), [no_dates_note(PHONE_NAME), room]);
        // The phone's own move loses nothing and needs no room.
        let zone = Arc::new(phone(true).with_facts(|facts| facts.free = Some(ByteSize::new(2))));
        assert_eq!(notes(&moved(&zone, &[S]).1), []);
    }

    #[test]
    fn an_item_that_gets_no_name_in_its_doubled_folder_makes_no_folder() {
        // Listed under a number, it gets its own name before it moves, and not where another entry may be its folder.
        let zone = || {
            let zone =
                empty(true).with_node("/C/a.jpg", file(b"the first")).with_twin("/C/a.jpg", "a (2).jpg", file(NEW));
            zone.with_node("/C/b.jpg", file(b"b")).with_second_entry("/C", "c")
        };
        let into = |items: &[&str]| into_new(items.iter().map(|item| on_phone(item)).collect(), on_phone("/A"));
        let refused = ReportLine { kind: LineKind::Refused, text: super::super::doubled_folder::refusal("C", "c") };
        let sides = sides(&[], zone());
        let questions = names(&[]);
        let report = sides.run(&into(&["/C/a (2).jpg"]), &questions).result.unwrap();
        assert_eq!((report.lines, questions.questions()), (vec![refused.clone()], Vec::new()));
        sides.the_phone_is_untouched();

        // What has its own name goes, and the other one is said.
        let zone = Arc::new(zone());
        let sides = super::sides(&[], Arc::clone(&zone));
        let report = sides.run(&into(&["/C/a (2).jpg", "/C/b.jpg"]), &names(&["new"])).result.unwrap();
        assert_eq!((report.items_done, report.lines), (1, vec![refused]));
        holds(&zone, "/A/new/b.jpg", b"b");
        holds(&zone, "/C/a (2).jpg", NEW);
    }

    #[test]
    fn an_item_that_cannot_get_its_name_makes_no_folder() {
        // Listed under a number on a phone that cannot rename: it never moves.
        let twins = || empty(false).with_node(S, file(b"the first")).with_twin(S, "a (2).jpg", file(NEW));
        let cannot = ReportLine { kind: LineKind::Refused, text: ZoneError::Unsupported.text("a (2).jpg", PHONE_NAME) };
        let sides = sides(&[], twins());
        let questions = names(&[]);
        let report = sides.run(&on_the_phone(&["/A/a (2).jpg"]), &questions).result.unwrap();
        assert_eq!((report.lines, questions.questions()), (vec![cannot.clone()], Vec::new()));
        sides.the_phone_is_untouched();

        let zone = Arc::new(twins());
        let (ran, asked) = moved(&zone, &[S, "/A/a (2).jpg"]);
        let report = ran.result.unwrap();
        let stays = beside(LineKind::Note, REPORT_ONE_FILE_TAKEN, "a.jpg", "a (2).jpg");
        assert_eq!((report.items_done, report.lines), (1, vec![cannot, stays]));
        let message = asked.view(QuestionId::new(1)).message.unwrap();
        assert_eq!(message.args()["count"], TextArg::Count(1), "only what goes is named");
    }

    #[test]
    fn what_was_left_out_is_said_also_when_no_folder_could_be_made() {
        let zone = phone(true).ignoring_case().with_node("/A/b.jpg", file(b"b"));
        let zone = Arc::new(zone.failing(ZoneCallKind::MakeFolder, odd()));
        let (_, report) = failed(moved(&zone, &["/A/A.JPG", "/A/b.jpg"]).0.result);
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "A.JPG")]);
    }

    #[test]
    fn a_parent_in_another_case_gets_the_items_into_the_folder_that_was_made() {
        let across = sides(&[Node::File("b.txt", 3)], phone(true).ignoring_case());
        let operation = into_new(vec![across.sandbox.at("b.txt")], on_phone("/a"));
        let report = across.run(&operation, &names(&["new"])).result.unwrap();
        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert!(bytes_at(&across.phone, "/A/new/b.txt").is_some(), "{:?}", across.phone.files());
    }

    #[test]
    fn an_error_is_asked_about_and_the_folder_stays() {
        let zone = Arc::new(phone(true).failing(ZoneCallKind::MoveTo, odd()));
        let questions = ScriptedQuestions::new(vec![name("new"), key(AnswerKey::Skip)]);
        let report = sides(&[], Arc::clone(&zone)).run(&on_the_phone(&[S]), &questions).result.unwrap();
        assert_eq!((&report.lines[..], &report.land_on), (&[skipped(&odd(), "a.jpg")][..], &Some("new".into())));
        stays(&zone, &report);
        assert!(zone.files().contains_key(Path::new(NEW_FOLDER)));
    }

    #[test]
    fn what_a_phone_cannot_keep_is_left_out_and_alone_makes_no_folder() {
        let sides = sides(&[Node::File("b.txt", 3)], empty(true));
        std::os::unix::fs::symlink("b.txt", sides.sandbox.home("l")).unwrap();
        let link = into_new(vec![sides.sandbox.at("l")], on_phone("/A"));
        let questions = names(&[]);
        let report = sides.run(&link, &questions).result.unwrap();
        let mut refused = line(LineKind::Refused, REPORT_REFUSED_LINK, "l");
        refused.text = refused.text.with("zone", TextArg::Text(PHONE_NAME.to_owned()));
        assert_eq!((report.lines, questions.questions()), (vec![refused], Vec::new()));
        sides.the_phone_is_untouched();
    }

    #[test]
    fn a_source_changed_in_the_question_is_skipped() {
        let zone = Arc::new(phone(true));
        let other = Arc::clone(&zone);
        let questions = Meanwhile::new(vec![name("new")], 0, move || other.write_over(S, file(b"another")));
        let report = sides(&[], Arc::clone(&zone)).run(&on_the_phone(&[S]), &questions).result.unwrap();
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "a.jpg")]);
        holds(&zone, S, b"another");
    }
}

mod positive {
    use super::*;

    #[test]
    fn moves_the_items_and_lands_on_the_folder() {
        for renames in [true, false] {
            let zone = Arc::new(phone(renames).with_node("/A/trip/x", file(b"x")));

            let (ran, asked) = moved(&zone, &[S, "/A/trip"]);

            let report = ran.result.unwrap();
            assert_eq!((report.items_done, &report.lines), (2, &Vec::new()));
            assert_eq!(report.done, [S, "/A/trip"].map(PathBuf::from));
            assert_eq!(report.land_on, Some("new".into()));
            assert_eq!(zone.acts(), [made(), move_to(S, THERE), move_to("/A/trip", "/A/new/trip")]);
            // Each is read before its move, and in its new place.
            assert_eq!(zone.reads(), [S, THERE, "/A/trip/x", "/A/new/trip/x"].map(PathBuf::from));
            holds(&zone, THERE, NEW);
            holds(&zone, "/A/new/trip/x", b"x");
            let taken = NameSet::new(["a.jpg", "trip"].map(str::to_owned));
            let items = ["a.jpg", "trip"].map(str::to_owned);
            assert_eq!(asked, into_new_folder_question("New folder", taken, &items, None));
        }
    }

    #[test]
    fn a_phone_that_moves_nothing_copies_within_then_removes() {
        let zone = Arc::new(copying(phone(false)));
        let report = moved(&zone, &[S]).0.result.unwrap();
        assert_eq!((report.items_done, report.lines), (1, vec![undated("a.jpg")]));
        assert_eq!(zone.acts(), [made(), within(S, THERE), removed(S)]);
    }

    #[test]
    fn goes_across_in_both_directions() {
        let sides = |nodes: &[Node<'_>]| -> Sides { sides(nodes, phone(true)) };
        let across = sides(&[Node::Folder("dst")]);
        let ran = across.run(&into_new(vec![on_phone(S)], across.sandbox.at("dst")), &names(&["new"]));
        assert_eq!(ran.result.unwrap().items_done, 1);
        assert_eq!(fs::read(across.sandbox.home("dst/new/a.jpg")).unwrap(), NEW);
        assert_eq!(bytes_at(&across.phone, S), None);

        let across = sides(&[Node::File("b.txt", 3)]);
        let source = across.sandbox.home("b.txt");
        let bytes = fs::read(&source).unwrap();
        let ran = across.run(&into_new(vec![across.sandbox.at("b.txt")], on_phone("/A")), &names(&["new"]));
        assert_eq!(ran.result.unwrap().land_on, Some("new".into()));
        assert_eq!(bytes_at(&across.phone, "/A/new/b.txt"), Some(bytes));
        assert!(!source.exists());
    }

    #[test]
    fn nothing_at_all_asks_nothing() {
        let sides = sides(&[], phone(true));
        let ran = sides.run(&into_new(Vec::new(), on_phone("/A")), &names(&[]));
        assert_eq!(ran.result, Ok(OperationReport::default()));
        sides.the_phone_is_untouched();
    }
}
