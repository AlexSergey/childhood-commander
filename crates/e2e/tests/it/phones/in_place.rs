//! What a panel does to the items of a phone in place, in the composed app: what is sent, in which order, and what is
//! never sent.

use commander_core::{
    AnswerKey, DeleteMode, FieldAnswer, FieldId, FieldValue, LineKind, OperationOutcome, OperationReport, PanelId,
    QuestionBody, QuestionView, ReportLine, SelectRequest, Text, TextArg, ZoneError, ZoneView, core_text,
};
use commander_testing::{FakePhone, Node, PhoneCall, PhoneOperation as Op};

use super::support::{App, file_calls};

const LEFT: PanelId = PanelId::Left;
const ZONE: &str = "My phone — Internal";
/// The first storage of a fake phone.
const STORAGE: u32 = 0x0001_0001;

fn phone(nodes: &[Node<'_>]) -> FakePhone {
    FakePhone::new("My phone").with_storage("Internal", 1 << 30, 1 << 31, nodes)
}

/// The app with `phone` in the left panel, at the folder of these names.
#[track_caller]
fn shown(phone: &FakePhone, names: &[&str]) -> (App, ZoneView) {
    let mut app = App::start();
    app.bus.plug(phone);
    let zone = app.until_phones(&[ZONE]).remove(0);
    app.open(LEFT, &zone, names);
    (app, zone)
}

/// The question of a permanent delete of `name`.
#[track_caller]
fn asked_to_delete(app: &mut App, name: &str) -> Box<QuestionView> {
    app.point_at(LEFT, name);
    app.run(LEFT, "delete");
    let question = app.until_question();
    let is_permanent = matches!(question.body, QuestionBody::Delete { mode: DeleteMode::Permanent, count: 1, .. });
    assert!(is_permanent && question.default == AnswerKey::Cancel, "{question:?}");
    question
}

/// `name` deleted for good, the question answered with yes.
#[track_caller]
fn deleted(app: &mut App, name: &str) -> OperationOutcome {
    let question = asked_to_delete(app, name);
    app.answer(&question);
    app.until_finished()
}

/// The question of a rename of `name`.
#[track_caller]
fn asked_to_rename(app: &mut App, name: &str) -> Box<QuestionView> {
    app.point_at(LEFT, name);
    app.run(LEFT, "rename");
    app.until_question()
}

fn name_typed(name: &str) -> Vec<FieldAnswer> {
    vec![FieldAnswer { field: FieldId::new("name").unwrap(), value: FieldValue::Text(name.to_owned()) }]
}

/// Confirms `question` with `name` typed.
#[track_caller]
fn typed(app: &App, question: &QuestionView, name: &str) {
    app.engine().answer_question(question.id, AnswerKey::Confirm, false, name_typed(name)).unwrap();
}

#[track_caller]
fn done(outcome: OperationOutcome) -> OperationReport {
    match outcome {
        OperationOutcome::Done { report } => report,
        other => unreachable!("{other:?}"),
    }
}

#[track_caller]
fn failed(outcome: OperationOutcome) -> (Text, OperationReport) {
    match outcome {
        OperationOutcome::Failed { reason, report } => (reason, report),
        other => unreachable!("{other:?}"),
    }
}

fn line(kind: LineKind, key: commander_core::CoreKey, name: &str) -> ReportLine {
    ReportLine { kind, text: core_text(key).with("name", TextArg::Text(name.to_owned())) }
}

/// The line of an act on `name` that nobody knows the end of.
fn unknown(name: &str) -> ReportLine {
    ReportLine { kind: LineKind::Failed, text: ZoneError::Unconfirmed.text(name, ZONE) }
}

fn handle(phone: &FakePhone, path: &str) -> u32 {
    phone.objects("Internal").iter().find(|object| object.path == path).unwrap().handle
}

/// The paths on the phone, in order.
fn paths(phone: &FakePhone) -> Vec<String> {
    let mut paths: Vec<_> = phone.objects("Internal").into_iter().map(|object| object.path).collect();
    paths.sort();
    paths
}

/// The handles that were sent to be deleted, in order.
fn sent_to_go(phone: &FakePhone) -> Vec<u32> {
    phone.calls().iter().filter(|call| call.operation == Op::DeleteObject).map(|call| call.parameters[0]).collect()
}

fn sends(phone: &FakePhone, operation: Op) -> usize {
    phone.calls().iter().filter(|call| call.operation == operation).count()
}

mod negative {
    use commander_core::{
        OPERATION_REFUSED_NO_RENAME, OPERATION_REFUSED_NO_TRASH, OPERATION_ZONE_GONE, REPORT_KEPT_NEW_ITEMS,
        REPORT_LEFT_UNFINISHED, REPORT_ONE_OF_TWO, REPORT_SKIPPED_CHANGED, one_file_note,
    };
    use commander_testing::{Ability, Fault, Leftover};

    use super::*;

    const TREE: [Node<'static>; 4] =
        [Node::File("x/in/a.jpg", 3), Node::File("x/in/b.jpg", 4), Node::File("x/c.jpg", 5), Node::File("z.jpg", 6)];

    /// The phone deletes a folder with all that is in it, so this is what keeps a file that nobody named.
    #[test]
    fn a_delete_never_sends_a_folder_that_holds_something() {
        for phone in [phone(&TREE), phone(&TREE).like_the_first()] {
            let (mut app, _) = shown(&phone, &[]);
            let folders = [handle(&phone, "x"), handle(&phone, "x/in")];
            let files = ["x/in/b.jpg", "x/in/a.jpg", "x/c.jpg"].map(|path| handle(&phone, path));

            let report = done(deleted(&mut app, "x"));

            assert_eq!((report.items_done, report.bytes_done.get(), report.lines), (1, 12, Vec::new()));
            assert_eq!(paths(&phone), ["z.jpg"]);
            // One for each entry, children first; never 0, which is the root, nor all ones, which is everything.
            let [x, inside] = folders;
            let [b, a, c] = files;
            assert_eq!(sent_to_go(&phone), [b, a, inside, c, x]);
            let calls = file_calls(&phone);
            for (at, call) in calls.iter().enumerate().filter(|(_, call)| call.operation == Op::DeleteObject) {
                let gone = call.parameters[0];
                let PhoneCall { operation, parameters, .. } = &calls[at - 1];
                if folders.contains(&gone) {
                    assert_eq!((*operation, &parameters[..]), (Op::GetObjectHandles, &[STORAGE, 0, gone][..]));
                } else {
                    assert_eq!((*operation, &parameters[..]), (Op::GetObjectInfo, &[gone][..]));
                }
            }
            app.end(&phone);
        }
    }

    #[test]
    fn a_folder_that_gained_a_file_in_the_question_stays_with_it() {
        let phone = phone(&TREE);
        let (mut app, _) = shown(&phone, &[]);
        let question = asked_to_delete(&mut app, "x");
        phone.add_on_phone("Internal", Node::File("x/in/new.jpg", 9));
        app.answer(&question);

        let report = done(app.until_finished());

        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_KEPT_NEW_ITEMS, "in")]);
        assert_eq!((report.items_done, sent_to_go(&phone).len()), (0, 3));
        assert_eq!(paths(&phone), ["x", "x/in", "x/in/new.jpg", "z.jpg"]);
        app.end(&phone);
    }

    #[test]
    fn what_is_called_a_file_by_now_is_never_deleted_with_what_it_holds() {
        let phone = phone(&TREE);
        let (mut app, _) = shown(&phone, &[]);
        let question = asked_to_delete(&mut app, "x");
        phone.add_on_phone("Internal", Node::File("x/in/new.jpg", 9));
        phone.mistake_kind("Internal/x/in");
        app.answer(&question);

        let report = done(app.until_finished());

        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "in")]);
        assert_eq!(report.items_done, 0);
        assert_eq!(paths(&phone), ["x", "x/in", "x/in/new.jpg", "z.jpg"]);
        app.end(&phone);
    }

    #[test]
    fn a_broken_list_keeps_its_folder() {
        let phone = phone(&[Node::Folder("x"), Node::File("z.jpg", 6)]);
        let (mut app, _) = shown(&phone, &[]);
        let question = asked_to_delete(&mut app, "x");
        // The next list is the one that is to say that the folder is empty.
        phone.fail(Fault::TrailingBytes { operation: Op::GetObjectHandles });
        app.answer(&question);

        let (_, report) = failed(app.until_finished());

        assert_eq!((report.items_done, report.lines), (0, vec![unknown("x")]));
        assert_eq!(sent_to_go(&phone), Vec::<u32>::new());
        assert_eq!(paths(&phone), ["x", "z.jpg"]);
        app.end(&phone);
    }

    #[test]
    fn one_of_two_handles_of_one_file_is_deleted_once_and_its_folder_stays() {
        for (leftover, said, times) in [
            (Leftover::StillListed, line(LineKind::Skipped, REPORT_KEPT_NEW_ITEMS, "x"), 2),
            (Leftover::Unknown, line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "A.JPG"), 1),
            (Leftover::Refused, line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "A.JPG"), 1),
        ] {
            let phone = phone(&[Node::File("x/a.jpg", 3)]).like_the_first().with_leftover(leftover);
            let phone = phone.with_second_entry("Internal/x/a.jpg", "A.JPG");
            let (mut app, _) = shown(&phone, &[]);
            let (folder, first) = (handle(&phone, "x"), handle(&phone, "x/a.jpg"));

            let report = done(deleted(&mut app, "x"));

            assert_eq!((report.items_done, report.lines), (0, vec![said]), "{leftover:?}");
            let sent = sent_to_go(&phone);
            assert_eq!((sent[0], sent.len()), (first, times), "{leftover:?}");
            assert!(!sent.contains(&folder) && sent.iter().filter(|sent| **sent == first).count() == 1, "{sent:?}");
            assert!(paths(&phone).contains(&"x".to_owned()));
            app.end(&phone);
        }
    }

    #[test]
    fn a_chosen_entry_that_the_phone_lists_on_is_not_counted() {
        let phone = phone(&[Node::File("a.jpg", 3), Node::File("b.jpg", 4)]).like_the_first();
        let phone = phone.with_second_entry("Internal/a.jpg", "A.JPG");
        let (mut app, _) = shown(&phone, &[]);
        app.engine().select(LEFT, SelectRequest::All).unwrap();
        app.run(LEFT, "delete");
        let question = app.until_question();
        app.answer(&question);

        let report = done(app.until_finished());

        // One of the two took the file; the other is called deleted too, and is there all the same.
        assert_eq!((report.items_done, report.bytes_done.get()), (2, 7));
        let left = paths(&phone);
        assert_eq!((report.lines, left.len()), (vec![unknown(&left[0])], 1));
        assert_eq!(sent_to_go(&phone).len(), 3);
        app.end(&phone);
    }

    #[test]
    fn a_folder_is_never_made_where_the_phone_puts_it_elsewhere() {
        let phone = phone(&[Node::File("x/a.jpg", 3)]);
        let (mut app, _) = shown(&phone, &["x"]);
        phone.fail(Fault::PutsElsewhere { storage: None, parent: Some(99), handle: None });
        app.run(LEFT, "make-folder");
        let question = app.until_question();
        typed(&app, &question, "new");

        let (reason, report) = failed(app.until_finished());

        assert_eq!(reason, ZoneError::Failed { kind: "put-elsewhere".to_owned() }.text("new", ZONE));
        let left = core_text(REPORT_LEFT_UNFINISHED)
            .with("name", TextArg::Text("new".to_owned()))
            .with("zone", TextArg::Text(ZONE.to_owned()))
            .with("left", TextArg::Path("/x/new".to_owned()));
        assert_eq!(report.lines, [ReportLine { kind: LineKind::Failed, text: left }]);
        assert_eq!((report.land_on, sent_to_go(&phone)), (None, Vec::new()));
        app.end(&phone);
    }

    #[test]
    fn the_trash_sends_nothing() {
        let phone = phone(&TREE);
        let (mut app, _) = shown(&phone, &[]);
        app.point_at(LEFT, "x");
        let came = phone.calls();

        app.run(LEFT, "trash");

        let reason = match app.until_finished() {
            OperationOutcome::Refused { reason } => reason,
            other => unreachable!("{other:?}"),
        };
        assert_eq!(reason, core_text(OPERATION_REFUSED_NO_TRASH).with("zone", TextArg::Text(ZONE.to_owned())));
        assert!(!app.seen.iter().any(|event| matches!(event, commander_core::Event::QuestionAsked { .. })));
        assert_eq!(phone.calls(), came);
        app.end(&phone);
    }

    #[test]
    fn an_unplug_after_the_first_delete_leaves_the_rest() {
        let phone = phone(&TREE);
        let (mut app, _) = shown(&phone, &[]);
        phone.fail_at(2, Fault::UnplugAfter { operation: Op::DeleteObject, bytes: 0 });

        let (reason, report) = failed(deleted(&mut app, "x"));

        assert_eq!(reason, core_text(OPERATION_ZONE_GONE));
        assert_eq!(report.lines, [unknown("a.jpg")]);
        assert_eq!((report.items_done, report.bytes_done.get(), report.done), (0, 4, Vec::new()));
        assert_eq!(sent_to_go(&phone).len(), 2);
        assert_eq!(paths(&phone), ["x", "x/c.jpg", "x/in", "x/in/a.jpg", "z.jpg"]);
        app.end(&phone);
    }

    #[test]
    fn a_silent_delete_is_unknown_and_is_never_sent_again() {
        let phone = phone(&TREE);
        let (mut app, _) = shown(&phone, &[]);
        phone.fail(Fault::Silent { operation: Op::DeleteObject });

        let (_, report) = failed(deleted(&mut app, "x"));

        assert_eq!((report.lines, report.items_done), (vec![unknown("b.jpg")], 0));
        assert_eq!(sent_to_go(&phone).len(), 1);
        app.end(&phone);
    }

    #[test]
    fn a_replug_in_the_question_deletes_nothing() {
        let phone = phone(&[Node::File("0.jpg", 3), Node::File("a.jpg", 3), Node::File("b.jpg", 3)]);
        let (mut app, _) = shown(&phone, &[]);
        let before = handle(&phone, "a.jpg");
        let question = asked_to_delete(&mut app, "a.jpg");

        let other = app.replug_unseen(&phone, ZONE);
        assert_eq!(handle(&phone, "0.jpg"), before, "the old handle is another file");
        app.answer(&question);

        let report = done(app.until_finished());
        assert_eq!(
            (report.items_done, report.lines),
            (0, vec![line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "a.jpg")])
        );
        assert_eq!((sent_to_go(&phone), paths(&phone).len()), (Vec::new(), 3));
        app.end_all(&[&phone, &other]);
    }

    #[test]
    fn one_of_two_equal_names_is_deleted_by_its_own_handle() {
        let phone = phone(&[Node::File("a.jpg", 3)]).with_twin("Internal/a.jpg");
        let (mut app, _) = shown(&phone, &[]);
        let twin = phone.objects("Internal").iter().find(|object| object.size == Some(7)).unwrap().handle;
        let question = asked_to_delete(&mut app, "a (2).jpg");
        let QuestionBody::Delete { notes, .. } = &question.body else { unreachable!() };
        assert_eq!(notes, &[one_file_note("a (2).jpg", "a.jpg", ZONE)]);
        app.answer(&question);

        let report = done(app.until_finished());

        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert_eq!(sent_to_go(&phone), [twin]);
        let left: Vec<_> = phone.objects("Internal").into_iter().map(|object| (object.path, object.size)).collect();
        assert_eq!(left, [("a.jpg".to_owned(), Some(3))]);
        app.end(&phone);
    }

    /// The panel shows the old name: the run asks the phone itself. Two cases of a name the field tells by itself; that
    /// `ss` is an `ß` there, only the phone's rule does.
    #[test]
    fn a_name_renamed_on_the_phone_after_the_panel_listed_it_is_asked_again() {
        let late: fn(&FakePhone) = |phone| phone.hold_events(true);
        let unheard_ones = [
            ("make-folder", late),
            ("make-file", late),
            ("make-file", FakePhone::without_events),
            ("rename", late),
            ("rename", FakePhone::without_events),
        ];
        for (action, unheard) in unheard_ones {
            let phone = phone(&[Node::File("a", 3), Node::File("c", 4)]).ignoring_case();
            let (mut app, _) = shown(&phone, &[]);
            unheard(&phone);
            phone.rename_on_phone("Internal/a", "straße");
            app.point_at(LEFT, "c");
            app.run(LEFT, action);
            let question = app.until_question();

            typed(&app, &question, "strasse");

            let again = app.until_question();
            assert_eq!(again.problems.len(), 1, "{again:?}");
            assert_eq!(again.problems[0].text.key().as_str(), "core.field.problem.taken");
            assert_eq!((sends(&phone, Op::SendObjectInfo), sends(&phone, Op::SetPropertyValue)), (0, 0), "{action}");
            typed(&app, &again, "b");
            assert_eq!(done(app.until_finished()).items_done, 1);
            let left: &[&str] = if action == "rename" { &["b", "straße"] } else { &["b", "c", "straße"] };
            assert_eq!(paths(&phone), left, "{action}");
            app.end(&phone);
        }
    }

    #[test]
    fn a_rename_onto_another_case_never_reaches_the_phone() {
        let phone = phone(&[Node::File("a.jpg", 3), Node::File("B.jpg", 4), Node::File("straße", 5)]).ignoring_case();
        let (mut app, _) = shown(&phone, &[]);
        let question = asked_to_rename(&mut app, "a.jpg");

        // The field tells another case by itself, the phone's rule that `ss` is an `ß` there.
        let values = name_typed("b.JPG");
        assert!(app.engine().answer_question(question.id, AnswerKey::Confirm, false, values).is_err());
        typed(&app, &question, "strasse");

        let again = app.until_question();
        assert_eq!(again.problems[0].text.key().as_str(), "core.field.problem.taken");
        app.engine().answer_question(again.id, AnswerKey::Cancel, false, Vec::new()).unwrap();
        assert!(matches!(app.until_finished(), OperationOutcome::Cancelled { .. }));
        assert_eq!(sends(&phone, Op::SetPropertyValue), 0);
        assert_eq!(paths(&phone), ["B.jpg", "a.jpg", "straße"]);
        app.end(&phone);
    }

    #[test]
    fn a_phone_that_cannot_rename_is_said_before_any_question() {
        let phone = phone(&TREE).without(Ability::Rename);
        let (mut app, _) = shown(&phone, &[]);
        app.point_at(LEFT, "z.jpg");

        app.run(LEFT, "rename");

        let reason = match app.until_finished() {
            OperationOutcome::Refused { reason } => reason,
            other => unreachable!("{other:?}"),
        };
        assert_eq!(reason, core_text(OPERATION_REFUSED_NO_RENAME).with("zone", TextArg::Text(ZONE.to_owned())));
        assert!(!app.seen.iter().any(|event| matches!(event, commander_core::Event::QuestionAsked { .. })));
        app.end(&phone);
    }

    #[test]
    fn a_rename_without_an_answer_is_unknown_and_is_never_sent_again() {
        for fault in [
            Fault::Silent { operation: Op::SetPropertyValue },
            Fault::UnplugAfter { operation: Op::SetPropertyValue, bytes: 0 },
        ] {
            let phone = phone(&TREE);
            let (mut app, _) = shown(&phone, &[]);
            phone.fail(fault.clone());
            let question = asked_to_rename(&mut app, "z.jpg");
            typed(&app, &question, "y.jpg");

            let (_, report) = failed(app.until_finished());

            let path = |name: &str| TextArg::Path(format!("/{name}"));
            let text = core_text(REPORT_ONE_OF_TWO)
                .with("name", TextArg::Text("z.jpg".to_owned()))
                .with("zone", TextArg::Text(ZONE.to_owned()))
                .with("one", path("z.jpg"))
                .with("other", path("y.jpg"));
            let either = ReportLine { kind: LineKind::Failed, text };
            assert_eq!(report.lines, [either], "{fault:?}");
            assert_eq!((report.items_done, report.land_on), (0, None));
            assert_eq!((sends(&phone, Op::SetPropertyValue), sent_to_go(&phone)), (1, Vec::new()));
            app.end(&phone);
        }
    }

    #[test]
    fn a_replug_in_the_question_renames_nothing() {
        let phone = phone(&[Node::File("0.jpg", 3), Node::File("a.jpg", 3), Node::File("b.jpg", 3)]);
        let (mut app, _) = shown(&phone, &[]);
        let before = handle(&phone, "a.jpg");
        let question = asked_to_rename(&mut app, "a.jpg");

        let other = app.replug_unseen(&phone, ZONE);
        assert_eq!(handle(&phone, "0.jpg"), before, "the old handle is another file");
        typed(&app, &question, "c.jpg");

        let report = done(app.until_finished());
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "a.jpg")]);
        assert_eq!((sends(&phone, Op::SetPropertyValue), paths(&phone)[1].as_str()), (0, "a.jpg"));
        app.end_all(&[&phone, &other]);
    }
}

mod positive {
    use commander_testing::Ability;

    use super::*;

    /// The other panel is inside the folder: it never shows another one's files for it.
    #[test]
    fn a_folder_that_the_other_panel_shows_is_renamed() {
        let phone = phone(&[Node::File("x/a.jpg", 3), Node::File("z.jpg", 4)]);
        let (mut app, zone) = shown(&phone, &[]);
        app.open(PanelId::Right, &zone, &["x"]);
        let question = asked_to_rename(&mut app, "x");
        typed(&app, &question, "y");

        let report = done(app.until_finished());

        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert_eq!(paths(&phone), ["y", "y/a.jpg", "z.jpg"]);
        app.until_panel(LEFT, |view| view.rows.entries.iter().any(|row| row.name == "y"));
        let right = app.snapshot().right;
        assert!(right.rows.entries.iter().all(|row| ["..", "a.jpg"].contains(&row.name.as_str())), "{right:?}");
        app.engine().open_parent(PanelId::Right).unwrap();
        app.until_shown(PanelId::Right, &zone, &[]);
        app.end(&phone);
    }

    #[test]
    fn a_list_saved_on_the_phone_loads_again() {
        let nodes = [Node::File("x/a.jpg", 3), Node::File("x/b.jpg", 4), Node::File("x/c.jpg", 5)];
        let phones = [phone(&nodes), phone(&nodes).like_the_first(), phone(&nodes).without(Ability::Rename)];
        for (phone, renames) in phones.into_iter().zip([1, 1, 0]) {
            let (mut app, zone) = shown(&phone, &["x"]);
            for name in ["a.jpg", "c.jpg"] {
                app.engine().select(LEFT, SelectRequest::Toggle { entry: app.row(LEFT, name) }).unwrap();
            }
            app.engine().save_selection(LEFT).unwrap();
            app.confirm();

            let report = done(app.until_finished());

            assert_eq!((report.items_done, report.lines), (1, Vec::new()));
            assert_eq!(paths(&phone), ["x", "x/a.jpg", "x/b.jpg", "x/c.jpg", "x/selection.txt"]);
            assert_eq!(phone.content("Internal/x/selection.txt").as_deref(), Some(&b"a.jpg\nc.jpg\n"[..]));
            assert_eq!((sends(&phone, Op::SetPropertyValue), sent_to_go(&phone)), (renames, Vec::new()));
            app.until_panel(LEFT, |view| view.rows.entries.iter().any(|row| row.name == "selection.txt"));
            app.engine().select(LEFT, SelectRequest::None).unwrap();

            app.engine().load_selection(LEFT, app.row(LEFT, "selection.txt")).unwrap();

            let view = app.until_panel(LEFT, |view| view.zone == zone.id && view.selected == 2);
            let selected = view.rows.entries.iter().filter(|row| row.selected).map(|row| row.name.as_str());
            assert_eq!(selected.collect::<Vec<_>>(), ["a.jpg", "c.jpg"]);
            app.end(&phone);
        }
    }

    #[test]
    fn a_new_folder_a_new_file_and_a_rename_show_in_the_panel() {
        for phone in [phone(&[Node::File("x/a.jpg", 3)]), phone(&[Node::File("x/a.jpg", 3)]).like_the_first()] {
            let (mut app, zone) = shown(&phone, &["x"]);

            // The rename is of the new file, where the cursor is by then.
            for (action, name) in [("make-folder", "new folder"), ("make-file", "y.txt"), ("rename", "z.txt")] {
                app.run(LEFT, action);
                let question = app.until_question();
                typed(&app, &question, name);
                let report = done(app.until_finished());
                assert_eq!((report.items_done, report.lines), (1, Vec::new()));

                let view = app.until_panel(LEFT, |view| {
                    let cursor = view.cursor.as_ref().map(|cursor| cursor.entry);
                    view.zone == zone.id
                        && view.rows.entries.iter().any(|row| row.name == name && Some(row.id) == cursor)
                });
                assert_eq!(view.folder.segments, ["x"]);
            }
            assert_eq!(paths(&phone), ["x", "x/a.jpg", "x/new folder", "x/z.txt"]);
            let file = phone.objects("Internal").into_iter().find(|object| object.path == "x/z.txt").unwrap();
            assert_eq!(file.size, Some(0));
            assert_eq!((sends(&phone, Op::SendObjectInfo), sends(&phone, Op::SendObject)), (2, 1));
            assert_eq!(sends(&phone, Op::SetPropertyValue), 1);
            app.end(&phone);
        }
    }
}
