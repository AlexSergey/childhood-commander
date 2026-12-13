//! Moves within one storage of a phone, from the folder `A` in the right panel to the folder `B` in the left one, by
//! the requests that came.

use commander_core::{
    OPERATION_REFUSED_DOUBLED_FOLDER, OPERATION_REFUSED_MISSING, OPERATION_REFUSED_UNREADABLE, REPORT_KEPT_REPLACED,
    REPORT_ONE_OF_TWO, REPORT_SKIPPED_ANSWERED, REPORT_SKIPPED_ONE_FILE, REPORT_SKIPPED_ONE_FOLDER,
    REPORT_SKIPPED_TWIN,
};

use super::*;

pub(super) const S: &str = "A/a.txt";
pub(super) const T: &str = "B/a.txt";
pub(super) const VISIBLE: &str = "B/a (2).txt";

/// A phone with these files; the folders `A` and `B` are there anyway.
pub(super) fn phone(renames: bool, files: &[(&str, u64)]) -> FakePhone {
    let files = files.iter().map(|(path, size)| Node::File(path, *size));
    second(renames, &[Node::Folder("A"), Node::Folder("B")].into_iter().chain(files).collect::<Vec<_>>())
}

/// `phone` with `to` in the left panel and `from` in the right one.
#[track_caller]
pub(super) fn at(phone: &FakePhone, from: &str, to: &str) -> App {
    let mut app = App::start();
    app.bus.plug(phone);
    let zone = app.until_phones(&[ZONE]).remove(0);
    app.open(LEFT, &zone, &[to]);
    // A zone that the other panel shows opens in the same folder.
    app.engine().open_zone(RIGHT, zone.id).unwrap();
    app.until_shown(RIGHT, &zone, &[to]);
    app.engine().open_parent(RIGHT).unwrap();
    app.until_shown(RIGHT, &zone, &[]);
    app.engine().open_entry(RIGHT, app.row(RIGHT, from)).unwrap();
    app.until_shown(RIGHT, &zone, &[from]);
    app
}

pub(super) fn shown(phone: &FakePhone) -> App {
    at(phone, "A", "B")
}

/// Moves `name`, or all that the panel shows, as `run_by` says.
#[track_caller]
pub(super) fn run(app: &mut App, name: Option<&str>, conflict: AnswerKey) -> OperationOutcome {
    run_by(app, "move", name, conflict)
}

/// Runs `action` on `name`, or on all that the panel shows, with yes to the first question, `conflict` to a conflict,
/// yes to the delete of an old one and Skip to an error.
#[track_caller]
pub(super) fn run_by(app: &mut App, action: &str, name: Option<&str>, conflict: AnswerKey) -> OperationOutcome {
    match name {
        Some(name) => app.point_at(RIGHT, name),
        None => app.engine().select(RIGHT, SelectRequest::All).unwrap(),
    }
    app.run(RIGHT, action);
    loop {
        match app.next() {
            Event::QuestionAsked { question } => {
                let title = question.title.key().as_str();
                let answer = [
                    (QUESTION_CONFLICT_TITLE, conflict),
                    (QUESTION_DELETE_FIRST_TITLE, AnswerKey::Replace),
                    (QUESTION_ERROR_TITLE, AnswerKey::Skip),
                ];
                let answer = answer.into_iter().find(|(key, _)| key.as_str() == title);
                let answer = answer.map_or(AnswerKey::Confirm, |(_, answer)| answer);
                app.engine().answer_question(question.id, answer, false, Vec::new()).unwrap();
            }
            Event::OperationFinished { outcome, .. } => return outcome,
            Event::ActionFailed { reason, .. } => unreachable!("the action failed: {reason:?}"),
            _ => {}
        }
    }
}

/// The requests that change something, in order.
pub(super) fn changes(phone: &FakePhone) -> Vec<(Op, u32)> {
    let acts = [
        Op::SendObjectInfo,
        Op::SendObject,
        Op::DeleteObject,
        Op::MoveObject,
        Op::SetPropertyValue,
        Op::BeginEditObject,
        Op::SendPartialObject,
        Op::TruncateObject,
        Op::EndEditObject,
    ];
    let calls = phone.calls().into_iter().filter(|call| acts.contains(&call.operation));
    calls.map(|call| (call.operation, call.parameters.first().copied().unwrap_or_default())).collect()
}

pub(super) fn has(report: &OperationReport, key: CoreKey) -> bool {
    report.lines.iter().any(|line| line.text.key().as_str() == key.as_str())
}

/// The answers to a conflict that the phone can act on.
pub(super) fn every_answer(renames: bool) -> &'static [AnswerKey] {
    let all = &[AnswerKey::Replace, AnswerKey::KeepBoth, AnswerKey::RenameExisting];
    if renames { all } else { &all[..2] }
}

/// As `lose_the_file`, in a folder.
pub(super) fn lose_the_file_of(phone: &FakePhone, folder: &str, name: &str) {
    let other = name.to_uppercase();
    phone.add_second_entry(&format!("Internal/{folder}/{name}"), &other);
    phone.remove_on_phone(&format!("Internal/{folder}/{other}"));
}

mod negative {
    use super::*;

    #[test]
    fn a_refused_move_gives_the_old_one_its_name_wire() {
        let phone = phone(true, &[(S, 3), (T, 5)]);
        let (new, old) = (content(&phone, S), content(&phone, T));
        let (from, to) = (handle_of(&phone, S), handle_of(&phone, T));
        let mut app = shown(&phone);
        phone.fail(Fault::Refuse { operation: Op::MoveObject, code: 0x200F });

        let report = done(run(&mut app, Some("a.txt"), AnswerKey::Replace));

        assert_eq!((report.items_done, report.lines.len()), (0, 1), "{:?}", report.lines);
        assert_eq!((content(&phone, S), content(&phone, T)), (new, old));
        let order = [(Op::SetPropertyValue, to), (Op::MoveObject, from), (Op::SetPropertyValue, to)];
        assert_eq!(changes(&phone), order);
        app.end(&phone);
    }

    #[test]
    fn a_general_error_of_a_move_may_come_after_it_and_names_both() {
        let phone = phone(true, &[(S, 3), (T, 5)]);
        let (new, old) = (content(&phone, S), content(&phone, T));
        let mut app = shown(&phone);
        phone.fail(Fault::Refuse { operation: Op::MoveObject, code: 0x2002 });

        let OperationOutcome::Failed { report, .. } = run(&mut app, Some("a.txt"), AnswerKey::Replace) else {
            unreachable!()
        };

        let hidden = "B/.a.txt.ccold-1-1";
        assert!(has(&report, REPORT_KEPT_REPLACED) && has(&report, REPORT_ONE_OF_TWO), "{:?}", report.lines);
        assert!(format!("{:?}", report.lines).contains(hidden), "{:?}", report.lines);
        assert_eq!((report.items_done, content(&phone, S), content(&phone, hidden)), (0, new, old));
        app.end(&phone);
    }

    #[test]
    fn a_source_without_its_file_never_costs_the_last_copy_wire() {
        for renames in [true, false] {
            for (leftover, acts) in [
                (Leftover::StillListed, LeftoverActs::Refused),
                (Leftover::StillListed, LeftoverActs::Done),
                (Leftover::Refused, LeftoverActs::Refused),
            ] {
                for answer in every_answer(renames) {
                    let phone = phone(renames, &[(S, 3), (T, 5)]).ignoring_case();
                    let phone = phone.with_leftover(leftover).with_leftover_acts(acts);
                    lose_the_file_of(&phone, "A", "a.txt");
                    let old = content(&phone, T);
                    let mut app = shown(&phone);

                    let report = done(run(&mut app, Some("a.txt"), *answer));

                    let what = format!("{renames} {leftover:?} {acts:?} {answer:?}: {:?}", report.lines);
                    assert_eq!((report.items_done, report.lines.len()), (0, 1), "{what}");
                    assert_eq!((changes(&phone), content(&phone, T)), (Vec::new(), old), "{what}");
                    app.end(&phone);
                }
            }
        }
    }

    #[test]
    fn a_move_that_was_only_called_done_removes_nothing_wire() {
        let phone = phone(true, &[(S, 3), (T, 5)]).ignoring_case().with_leftover_acts(LeftoverActs::Done);
        let old = content(&phone, T);
        let (from, to) = (handle_of(&phone, S), handle_of(&phone, T));
        let mut app = shown(&phone);
        phone.when(Op::MoveObject, 1, |phone| lose_the_file_of(phone, "A", "a.txt"));

        let report = done(run(&mut app, Some("a.txt"), AnswerKey::Replace));

        assert!(has(&report, REPORT_KEPT_REPLACED) && has(&report, REPORT_FAILED_CHANGED), "{:?}", report.lines);
        assert_eq!((report.items_done, content(&phone, VISIBLE)), (0, old));
        let order = [(Op::SetPropertyValue, to), (Op::MoveObject, from), (Op::SetPropertyValue, to)];
        assert_eq!(changes(&phone), order);
        app.end(&phone);
    }

    #[test]
    fn an_old_entry_without_its_file_costs_a_move_nothing_wire() {
        for renames in [true, false] {
            for (leftover, acts) in [
                (Leftover::StillListed, LeftoverActs::Refused),
                (Leftover::StillListed, LeftoverActs::Done),
                (Leftover::Refused, LeftoverActs::Refused),
            ] {
                let phone = phone(renames, &[(S, 3), (T, 5)]).ignoring_case();
                let phone = phone.with_leftover(leftover).with_leftover_acts(acts);
                lose_the_file_of(&phone, "B", "a.txt");
                let new = content(&phone, S);
                let mut app = shown(&phone);

                // A delete that the phone says it did in part ends the run.
                let report = report_of(run(&mut app, Some("a.txt"), AnswerKey::Replace));

                let what = format!("{renames} {leftover:?} {acts:?}: {:?}", report.lines);
                assert_eq!((report.items_done, report.lines.len()), (0, 1), "{what}");
                assert_eq!(content(&phone, S), new, "{what}");
                assert!(changes(&phone).iter().all(|(operation, _)| *operation != Op::MoveObject), "{what}");
                app.end(&phone);
            }
        }
    }

    #[test]
    fn nothing_is_written_into_a_folder_that_has_a_double_wire() {
        // Two folders on the list; whether they are one on the disk nobody knows. So `x` may be one file by two paths,
        // and a file that only the other one lists may lie where a new one lands.
        for (moves, action) in [(true, "move"), (false, "move"), (true, "copy")] {
            let phone = second(true, &[Node::File("Camera/x", 3), Node::File("camera/x", 3)]).ignoring_case();
            let phone = if moves { phone } else { phone.without(Ability::Move) };
            let objects = phone.objects("Internal");
            let mut app = at(&phone, "camera", "Camera");
            app.point_at(RIGHT, "x");
            app.run(RIGHT, action);

            let outcome = app.until_finished();

            let text = |text: &str| TextArg::Text(text.to_owned());
            let reason = core_text(OPERATION_REFUSED_DOUBLED_FOLDER)
                .with("name", text("Camera"))
                .with("other", text("camera"))
                .with("zone", text(ZONE));
            assert_eq!(outcome, OperationOutcome::Refused { reason }, "{action}");
            assert_eq!((changes(&phone), phone.objects("Internal")), (Vec::new(), objects));
            app.end(&phone);
        }
    }

    #[test]
    fn a_move_never_replaces_what_does_not_stand_alone_wire() {
        type Company = fn(&FakePhone);
        let companies: [(Company, CoreKey); 2] = [
            (|phone| phone.add_second_entry("Internal/B/a.txt", "A.TXT"), REPORT_SKIPPED_ONE_FILE),
            (|phone| phone.add_twin("Internal/B/a.txt"), REPORT_SKIPPED_TWIN),
        ];
        for renames in [true, false] {
            for (add, key) in companies {
                for is_late in [false, true] {
                    let phone = phone(renames, &[(S, 3), (T, 5)]).ignoring_case();
                    phone.without_events();
                    if !is_late {
                        add(&phone);
                    }
                    let (new, old) = (content(&phone, S), content(&phone, T));
                    let mut app = shown(&phone);
                    if is_late {
                        // As the source is read, after the answer.
                        phone.when(Op::GetPartialObject64, 1, add);
                    }

                    let report = done(run(&mut app, Some("a.txt"), AnswerKey::Replace));

                    let what = format!("{renames} {is_late}: {:?}", report.lines);
                    assert!(has(&report, key), "{what}");
                    assert_eq!((report.items_done, changes(&phone)), (0, Vec::new()), "{what}");
                    assert_eq!((content(&phone, S), content(&phone, T)), (new, old), "{what}");
                    app.end(&phone);
                }
            }
        }
    }

    #[test]
    fn nothing_is_merged_into_a_folder_that_may_be_one_with_another_wire() {
        // `x` is listed in the other folder alone; on the disk the two may be one.
        let files =
            [("A/Camera/x", 3), ("B/Camera/y", 5), ("B/camera/x", 7)].map(|(path, size)| Node::File(path, size));
        let phone = second(true, &files).ignoring_case();
        let objects = phone.objects("Internal");
        let mut app = shown(&phone);

        let report = done(run(&mut app, Some("Camera"), AnswerKey::Replace));

        assert!(has(&report, REPORT_SKIPPED_ONE_FOLDER), "{:?}", report.lines);
        assert_eq!((report.items_done, report.lines.len()), (0, 1));
        assert_eq!((changes(&phone), phone.objects("Internal")), (Vec::new(), objects));
        app.end(&phone);
    }

    #[test]
    fn a_numbered_source_is_refused_before_the_old_one_is_deleted_wire() {
        let phone = phone(false, &[(S, 3), ("B/a (2).txt", 5)]).with_twin("Internal/A/a.txt");
        let objects = phone.objects("Internal");
        let mut app = shown(&phone);

        let report = done(run(&mut app, Some("a (2).txt"), AnswerKey::Replace));

        assert_eq!(report.lines, [failed(&ZoneError::Unsupported, "a (2).txt", ZONE)]);
        assert_eq!((changes(&phone), phone.objects("Internal")), (Vec::new(), objects));
        app.end(&phone);
    }

    #[test]
    fn a_move_into_a_folder_that_is_another_by_now_moves_nothing() {
        type Meanwhile = fn(&FakePhone);
        let cases: [(&str, Option<CoreKey>, Meanwhile); 3] = [
            ("renamed", Some(OPERATION_REFUSED_UNREADABLE), |phone| phone.rename_on_phone("Internal/B", "C")),
            ("moved", Some(OPERATION_REFUSED_MISSING), |phone| phone.move_on_phone("Internal/B", "Internal/D")),
            ("another", None, |phone| {
                phone.rename_on_phone("Internal/B", "C");
                phone.add_on_phone("Internal", Node::Folder("B"));
            }),
        ];
        for (case, refusal, meanwhile) in cases {
            let phone = phone(true, &[(S, 3), ("D/x", 1)]);
            phone.without_events();
            let new = content(&phone, S);
            let mut app = shown(&phone);
            let question = asked(&mut app, RIGHT, "a.txt");
            // The answer is taken once the folder is another.
            meanwhile(&phone);
            app.answer(&question);

            let outcome = app.until_finished();
            if let Some(refusal) = refusal {
                // Looked at after the answer: the run has not begun.
                let OperationOutcome::Refused { reason } = outcome else { unreachable!("{case}: {outcome:?}") };
                assert_eq!(reason.key().as_str(), refusal.as_str(), "{case}");
            } else {
                let report = report_of(outcome);
                assert_eq!((report.items_done, report.lines.len()), (0, 1), "{case} {:?}", report.lines);
            }
            assert_eq!((changes(&phone), content(&phone, S)), (Vec::new(), new), "{case}");
            app.end(&phone);
        }
    }

    #[test]
    fn a_name_renamed_on_the_phone_after_the_panel_listed_it_stops_a_move() {
        for is_told in [true, false] {
            for renames in [true, false] {
                let phone = phone(renames, &[(S, 3), ("B/his.txt", 5)]).ignoring_case();
                if is_told {
                    phone.hold_events(true);
                } else {
                    phone.without_events();
                }
                let (new, his) = (content(&phone, S), content(&phone, "B/his.txt"));
                let mut app = shown(&phone);
                // Another case of the target: the phone would replace it in silence.
                phone.rename_on_phone("Internal/B/his.txt", "A.TXT");

                let report = done(run(&mut app, Some("a.txt"), AnswerKey::Skip));

                assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, "a.txt")], "{is_told}");
                assert_eq!((content(&phone, S), content(&phone, "B/A.TXT")), (new, his));
                assert_eq!(changes(&phone), []);
                app.end(&phone);
            }
        }
    }

    /// The folder `trip` is in both, and one file of it moves.
    fn trips() -> FakePhone {
        let phone = phone(true, &[("A/trip/x", 3), ("B/trip/his", 5)]);
        phone.without_events();
        phone
    }

    /// Done to the phone at its list of a folder number so.
    type Meanwhile = fn(&FakePhone, usize);

    #[test]
    fn a_moved_folder_is_removed_only_when_it_lists_nothing() {
        let whole = trips();
        let folder = handle_of(&whole, "A/trip");
        let mut app = shown(&whole);
        let before = whole.calls().len();
        assert_eq!(done(run(&mut app, Some("trip"), AnswerKey::Skip)).items_done, 1);
        let calls = whole.calls().split_off(before);
        let deleted = calls.iter().position(|call| call.operation == Op::DeleteObject).unwrap();
        assert_eq!((calls[deleted].parameters[0], calls[deleted - 1].operation), (folder, Op::GetObjectHandles));
        let lists = calls[..deleted].iter().filter(|call| call.operation == Op::GetObjectHandles).count();
        app.end(&whole);

        let cases: [(&str, Meanwhile); 3] = [
            ("a file by its info", |phone, _| {
                phone.when(Op::MoveObject, 1, |phone| phone.mistake_kind("Internal/A/trip"));
            }),
            ("a list that is broken", |phone, lists| {
                phone.fail_at(lists, Fault::TrailingBytes { operation: Op::GetObjectHandles });
            }),
            ("something is in it", |phone, lists| {
                phone.when(Op::GetObjectHandles, lists, |phone| {
                    phone.add_on_phone("Internal", Node::File("A/trip/late", 4));
                });
            }),
        ];
        for (case, meanwhile) in cases {
            let phone = trips();
            let moved = content(&phone, "A/trip/x");
            let mut app = shown(&phone);
            meanwhile(&phone, lists);

            let report = report_of(run(&mut app, Some("trip"), AnswerKey::Skip));

            assert_eq!((report.items_done, report.lines.len()), (0, 1), "{case} {:?}", report.lines);
            assert_eq!(deletes(&phone), Vec::<u32>::new(), "{case}");
            assert!(names(&phone).contains(&"A/trip".to_owned()), "{case}");
            assert_eq!(content(&phone, "B/trip/x"), moved, "{case}");
            app.end(&phone);
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_move_within_is_one_move_object() {
        for renames in [true, false] {
            let phone = phone(renames, &[(S, SIZE)]);
            phone.without_events();
            let (bytes, moved, folder) = (content(&phone, S), handle_of(&phone, S), handle_of(&phone, "B"));
            let mut app = shown(&phone);

            let report = done(run(&mut app, Some("a.txt"), AnswerKey::Skip));

            assert_eq!((report.items_done, report.lines), (1, Vec::new()));
            assert_eq!(changes(&phone), [(Op::MoveObject, moved)]);
            assert_eq!((content(&phone, T), content(&phone, S)), (bytes, None));
            let calls = phone.calls();
            let at = calls.iter().position(|call| call.operation == Op::MoveObject).unwrap();
            assert_eq!(calls[at].parameters, [moved, STORAGE, folder]);
            // It is read before and in its new place, its first bytes alone.
            let read = |call: &PhoneCall| call.operation == Op::GetPartialObject64;
            let reads: Vec<_> = calls.iter().filter(|call| read(call)).map(|call| call.parameters.clone()).collect();
            assert_eq!(reads, [[moved, 0, 0, u32::try_from(FIRST).unwrap()]; 2]);
            assert_eq!(calls[..at].iter().filter(|call| read(call)).count(), 1);
            app.end(&phone);
        }
    }

    #[test]
    fn two_equal_names_are_both_moved_within() {
        let phone = phone(true, &[(S, 3)]).with_twin("Internal/A/a.txt");
        let bytes = content(&phone, S);
        let mut app = shown(&phone);

        let report = done(run(&mut app, None, AnswerKey::Skip));

        assert_eq!((report.items_done, report.lines), (2, Vec::new()));
        assert_eq!(names(&phone).into_iter().filter(|name| name.starts_with("A/")).count(), 0);
        assert_eq!(content(&phone, T), bytes);
        // The twin of the fake is 7 bytes long.
        assert_eq!(content(&phone, VISIBLE).map(|twin| twin.len()), Some(7));
        app.end(&phone);
    }

    #[test]
    fn a_replace_within_moves_between_the_two_renames_of_the_old_one_wire() {
        let phone = phone(true, &[(S, 3), (T, 5)]);
        let (bytes, from, to) = (content(&phone, S), handle_of(&phone, S), handle_of(&phone, T));
        let mut app = shown(&phone);
        let report = done(run(&mut app, Some("a.txt"), AnswerKey::Replace));
        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert_eq!(changes(&phone), [(Op::SetPropertyValue, to), (Op::MoveObject, from), (Op::DeleteObject, to)]);
        assert_eq!((content(&phone, T), names(&phone).len()), (bytes, 3));
        app.end(&phone);
    }
}
