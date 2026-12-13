//! What a phone copies within itself, by the requests that came: a copy, a move where it moves nothing itself or into
//! its other storage, a copy under a new name, and a move into a new folder.

use commander_core::{
    FieldAnswer, FieldId, FieldValue, OPERATION_REFUSED_NO_COPY_WITHIN, REPORT_KEPT_PARTLY, REPORT_LEFT_UNFINISHED,
    REPORT_SKIPPED_ANSWERED,
};

use super::within::{S, T, changes, has, lose_the_file_of, phone, run, run_by, shown};
use super::*;

/// The action of a copy and of a move.
const BOTH: [&str; 2] = ["copy", "move"];

/// A phone that moves nothing itself.
fn copying(renames: bool, files: &[(&str, u64)]) -> FakePhone {
    phone(renames, files).without(Ability::Move)
}

/// The name of the next question answered with `name`.
#[track_caller]
fn name_it(app: &mut App, name: &str) {
    let question = app.until_question();
    let value = FieldValue::Text(name.to_owned());
    let values = vec![FieldAnswer { field: FieldId::new("name").unwrap(), value }];
    app.engine().answer_question(question.id, AnswerKey::Confirm, false, values).unwrap();
}

mod negative {
    use super::*;

    #[test]
    fn a_phone_that_cannot_copy_within_is_refused_before_the_question() {
        let phone = copying(true, &[(S, 3)]).without(Ability::Edits);
        let objects = phone.objects("Internal");
        let mut app = shown(&phone);
        for action in ["copy", "move", "copy-as", "move-to-new-folder"] {
            app.point_at(RIGHT, "a.txt");
            app.run(RIGHT, action);
            let reason = core_text(OPERATION_REFUSED_NO_COPY_WITHIN).with("zone", TextArg::Text(ZONE.to_owned()));
            assert_eq!(app.until_finished(), OperationOutcome::Refused { reason }, "{action}");
        }
        assert!(!app.seen.iter().any(|event| matches!(event, Event::QuestionAsked { .. })));
        assert_eq!((changes(&phone), phone.objects("Internal")), (Vec::new(), objects));
        app.end(&phone);
    }

    #[test]
    fn a_source_without_its_file_never_costs_the_last_copy_by_a_copy_wire() {
        for action in BOTH {
            for renames in [true, false] {
                for (leftover, acts) in [
                    (Leftover::StillListed, LeftoverActs::Refused),
                    (Leftover::StillListed, LeftoverActs::Done),
                    (Leftover::Refused, LeftoverActs::Refused),
                ] {
                    let phone = copying(renames, &[(S, 3), (T, 5)]).ignoring_case();
                    let phone = phone.with_leftover(leftover).with_leftover_acts(acts);
                    lose_the_file_of(&phone, "A", "a.txt");
                    let old = content(&phone, T);
                    let mut app = shown(&phone);

                    let report = done(run_by(&mut app, action, Some("a.txt"), AnswerKey::Replace));

                    let what = format!("{action} {renames} {leftover:?} {acts:?}: {:?}", report.lines);
                    assert_eq!((report.items_done, report.lines.len()), (0, 1), "{what}");
                    assert_eq!((changes(&phone), content(&phone, T)), (Vec::new(), old), "{what}");
                    app.end(&phone);
                }
            }
        }
    }

    #[test]
    fn a_copy_within_never_deletes_what_may_stand_for_an_old_file_wire() {
        for renames in [true, false] {
            // The announced entry gets no file, or a part of its bytes; another case of its name comes before.
            for (comes_at, operation, nth) in
                [(Op::SendObjectInfo, Op::SendObject, 1), (Op::SendPartialObject, Op::SendPartialObject, 2)]
            {
                let phone = copying(renames, &[(S, BLOCK + 10)]).ignoring_case();
                let new = content(&phone, S);
                // Of the folder `B` the name is one in any case.
                let part = if renames { "B/.a.txt.ccpart-1-1" } else { T };
                let other = part.to_uppercase();
                let mut app = shown(&phone);
                phone.without_events();
                let his = other.clone();
                phone.when(comes_at, 1, move |phone| phone.add_on_phone("Internal", Node::File(&his, 9)));
                phone.fail_at(nth, Fault::Refuse { operation, code: 0x200F });

                let report = report_of(run_by(&mut app, "copy", Some("a.txt"), AnswerKey::Skip));

                let what = format!("{renames} {operation:?}: {:?}", report.lines);
                assert!(has(&report, REPORT_LEFT_UNFINISHED), "{what}");
                assert_eq!((report.items_done, deletes(&phone)), (0, Vec::new()), "{what}");
                assert!(names(&phone).contains(&part.to_owned()), "{what}");
                // An entry that comes in the instant before a block is one file with ours by then, and gets its bytes:
                // the remaining risk of an edit.
                let length = if operation == Op::SendObject { 9 } else { BLOCK };
                let his = content(&phone, &other).map(|bytes| bytes.len() as u64);
                assert_eq!(his, Some(length), "{what}");
                assert_eq!(content(&phone, S), new, "{what}");
                app.end(&phone);
            }
        }
    }

    #[test]
    fn a_cancelled_copy_within_leaves_nothing_wire() {
        for action in BOTH {
            for renames in [true, false] {
                let phone = copying(renames, &[(S, 2 * BLOCK + 10)]);
                let objects = names(&phone);
                let mut app = shown(&phone);
                app.point_at(RIGHT, "a.txt");
                app.run(RIGHT, action);
                let question = app.until_question();
                let held = phone.hold_at(Op::SendPartialObject);
                app.answer(&question);
                assert!(held.wait_until_reached());
                let id = app.snapshot().operation.unwrap().id;
                app.engine().cancel_operation(id).unwrap();
                held.open();

                let outcome = app.until_finished();

                assert!(matches!(outcome, OperationOutcome::Cancelled { .. }), "{outcome:?}");
                assert_eq!(names(&phone), objects, "{action} {renames}");
                let acts = changes(&phone);
                let of = |operation| acts.iter().filter(|(of, _)| *of == operation).count();
                assert_eq!((of(Op::BeginEditObject), of(Op::EndEditObject), of(Op::DeleteObject)), (1, 1, 1));
                app.end(&phone);
            }
        }
    }

    #[test]
    fn a_name_renamed_on_the_phone_after_the_panel_listed_it_stops_a_copy_within() {
        for action in BOTH {
            for is_told in [true, false] {
                for renames in [true, false] {
                    let phone = copying(renames, &[(S, 3), ("B/his.txt", 5)]).ignoring_case();
                    if is_told {
                        phone.hold_events(true);
                    } else {
                        phone.without_events();
                    }
                    let (new, his) = (content(&phone, S), content(&phone, "B/his.txt"));
                    let mut app = shown(&phone);
                    phone.rename_on_phone("Internal/B/his.txt", "A.TXT");

                    let report = done(run_by(&mut app, action, Some("a.txt"), AnswerKey::Skip));

                    assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, "a.txt")]);
                    assert_eq!((content(&phone, S), content(&phone, "B/A.TXT")), (new, his));
                    assert_eq!(changes(&phone), []);
                    app.end(&phone);
                }
            }
        }
    }
}

mod positive {
    use super::*;

    /// The requests that change something, without their handles.
    fn acts(phone: &FakePhone) -> Vec<Op> {
        changes(phone).into_iter().map(|(operation, _)| operation).collect()
    }

    const COPY: [Op; 5] =
        [Op::SendObjectInfo, Op::SendObject, Op::BeginEditObject, Op::SendPartialObject, Op::EndEditObject];

    #[test]
    fn a_copy_within_is_never_streamed() {
        for renames in [true, false] {
            let phone = copying(renames, &[(S, SIZE)]);
            let bytes = content(&phone, S);
            let mut app = shown(&phone);

            let report = done(run_by(&mut app, "copy", Some("a.txt"), AnswerKey::Skip));

            assert_eq!((report.items_done, report.lines.len()), (1, 1), "{:?}", report.lines);
            assert!(has(&report, REPORT_KEPT_PARTLY), "its date");
            assert_eq!((content(&phone, S), content(&phone, T)), (bytes.clone(), bytes));
            let name = if renames { &[Op::SetPropertyValue][..] } else { &[] };
            assert_eq!(acts(&phone), [&COPY[..], name].concat());
            app.end(&phone);
        }
    }

    #[test]
    fn without_the_move_the_source_goes_after_its_copy() {
        for renames in [true, false] {
            let phone = copying(renames, &[(S, SIZE), ("A/trip/x", 7)]);
            let bytes = [content(&phone, S), content(&phone, "A/trip/x")];
            let mut app = shown(&phone);
            let whole = bytes[0].clone();
            phone.when(Op::DeleteObject, 1, move |phone| {
                // The folder comes first in the panel: its file is the first that goes.
                assert!(content(phone, "B/trip/x").is_some());
                assert_eq!(content(phone, S), whole);
            });

            let report = done(run(&mut app, None, AnswerKey::Skip));

            assert_eq!(report.items_done, 2, "{:?}", report.lines);
            assert_eq!([content(&phone, T), content(&phone, "B/trip/x")], bytes);
            assert_eq!(names(&phone).into_iter().filter(|name| name.starts_with("A/")).count(), 0);
            app.end(&phone);
        }
    }

    #[test]
    fn a_move_to_the_other_storage_copies_checks_and_deletes() {
        for renames in [true, false] {
            let phone = second(renames, &[Node::File("a.txt", SIZE)]).with_storage("Card", 1 << 30, 1 << 31, &[]);
            let (bytes, source) = (content(&phone, "a.txt"), handle_of(&phone, "a.txt"));
            let mut app = App::start();
            app.bus.plug(&phone);
            let zones = app.until_phones(&["My phone — Card", ZONE]);
            app.open(RIGHT, &zones[1], &[]);
            app.open(LEFT, &zones[0], &[]);
            let on_the_card = |phone: &FakePhone| phone.content("Card/a.txt");
            let whole = bytes.clone();
            phone.when(Op::DeleteObject, 1, move |phone| assert_eq!(on_the_card(phone), whole));

            let report = done(moved(&mut app, RIGHT, "a.txt"));

            assert_eq!(report.items_done, 1, "{:?}", report.lines);
            assert_eq!((on_the_card(&phone), content(&phone, "a.txt")), (bytes, None));
            let name = if renames { &[Op::SetPropertyValue][..] } else { &[] };
            assert_eq!(acts(&phone), [&COPY[..], name, &[Op::DeleteObject]].concat());
            assert_eq!(deletes(&phone), [source]);
            app.end(&phone);
        }
    }

    #[test]
    fn a_copy_under_a_new_name_is_made_beside_the_item() {
        for renames in [true, false] {
            let phone = phone(renames, &[(S, SIZE)]);
            let bytes = content(&phone, S);
            let mut app = shown(&phone);
            app.point_at(RIGHT, "a.txt");
            app.run(RIGHT, "copy-as");
            name_it(&mut app, "b.txt");

            let report = done(app.until_finished());

            assert_eq!((report.items_done, report.land_on), (1, Some("b.txt".into())));
            assert_eq!((content(&phone, S), content(&phone, "A/b.txt")), (bytes.clone(), bytes));
            assert_eq!(deletes(&phone), Vec::<u32>::new());
            app.end(&phone);
        }
    }

    #[test]
    fn a_move_into_a_new_folder_is_one_folder_and_one_move_object() {
        for renames in [true, false] {
            let phone = phone(renames, &[(S, SIZE)]);
            let (bytes, moved) = (content(&phone, S), handle_of(&phone, S));
            let mut app = shown(&phone);
            app.point_at(RIGHT, "a.txt");
            app.run(RIGHT, "move-to-new-folder");
            name_it(&mut app, "new");

            let report = done(app.until_finished());

            assert_eq!((report.items_done, &report.lines), (1, &Vec::new()));
            assert_eq!(report.land_on, Some("new".into()));
            assert_eq!((content(&phone, "A/new/a.txt"), content(&phone, S)), (bytes, None));
            assert_eq!(changes(&phone).last(), Some(&(Op::MoveObject, moved)));
            assert_eq!(acts(&phone), [Op::SendObjectInfo, Op::MoveObject]);
            app.end(&phone);
        }
    }
}
