//! Copies to a phone, from the Mac and from another phone, in the composed app: what is sent to it and in which order,
//! what each stop leaves there, and what is said of it.

use std::fs;
use std::sync::Arc;
use std::sync::mpsc;

use commander_app::Usb;
use commander_core::{
    AnswerKey, CoreKey, Event, LineKind, OPERATION_REFUSED_DEVELOPMENT, OPERATION_ZONE_GONE, OperationId,
    OperationOutcome, OperationReport, PanelId, QuestionView, REPORT_DELETED_FIRST, REPORT_DELETED_FIRST_UNKNOWN,
    REPORT_FAILED_CANCELLED, REPORT_FAILED_CHANGED, REPORT_FAILED_EXISTS, REPORT_FAILED_STILL_LISTED,
    REPORT_KEPT_REPLACED, REPORT_LEFT_UNFINISHED, REPORT_ONE_OF_TWO, REPORT_SKIPPED_ANSWERED,
    REPORT_SKIPPED_NOT_ITS_NAME, REPORT_SKIPPED_ONE_FILE, REPORT_SKIPPED_TWIN, ReportLine, SelectRequest, Text,
    TextArg, ZoneError, core_text,
};
use commander_testing::{
    Ability, FakePhone, Fault, Leftover, LeftoverActs, Node, PhoneCall, PhoneOperation as Op, TreeSnapshot,
};

use super::support::App;
use crate::support::GUARD;

const LEFT: PanelId = PanelId::Left;
const RIGHT: PanelId = PanelId::Right;
const ZONE: &str = "My phone — Internal";
/// The first storage of a fake phone.
const STORAGE: u32 = 0x0001_0001;
/// The root, as it is asked for.
const ROOT: u32 = u32::MAX;

/// What a file's first question for bytes asks, and then each.
const FIRST: u64 = 64 * 1024;

/// The hidden names of the first run for `a.txt`: of the new file and of the old one.
const NEW: &str = ".a.txt.ccpart-1-1";
const OLD: &str = ".a.txt.ccold-1-1";

type Reply = (AnswerKey, bool);

const REPLACE: Reply = (AnswerKey::Replace, false);
const SKIP: Reply = (AnswerKey::Skip, false);

fn phone(nodes: &[Node<'_>]) -> FakePhone {
    FakePhone::new("My phone").with_storage("Internal", 1 << 30, 1 << 31, nodes)
}

/// As `phone`, which renames or cannot.
fn placing(renames: bool, nodes: &[Node<'_>]) -> FakePhone {
    let phone = phone(nodes);
    if renames { phone } else { phone.without(Ability::Rename) }
}

/// The answers that lead to a Replace of one file.
fn replacing(renames: bool) -> Vec<Reply> {
    if renames { vec![REPLACE] } else { vec![REPLACE, REPLACE] }
}

/// Under which name the new `a.txt` is written.
fn written_at(renames: bool) -> &'static str {
    if renames { NEW } else { "a.txt" }
}

/// The app with `phone` in the left panel and the sandbox's home, which holds `nodes`, in the right one.
#[track_caller]
fn beside(phone: &FakePhone, nodes: &[(&str, u64)]) -> App {
    let below: Vec<(String, u64)> = nodes.iter().map(|(name, size)| (format!("sandbox/home/{name}"), *size)).collect();
    let nodes: Vec<Node<'_>> = below.iter().map(|(path, size)| Node::File(path, *size)).collect();
    let mut app = App::with(&nodes);
    app.bus.plug(phone);
    let zone = app.until_phones(&[ZONE]).remove(0);
    app.open(LEFT, &zone, &[]);
    app
}

/// `a.txt` of 3 bytes beside `phone`.
#[track_caller]
fn one_beside(phone: &FakePhone) -> App {
    beside(phone, &[("a.txt", 3)])
}

/// Starts the copy of everything in the right panel to the left one; its first question is answered with yes.
#[track_caller]
fn begin(app: &mut App) {
    app.engine().select(RIGHT, SelectRequest::All).unwrap();
    app.run(RIGHT, "copy");
    app.confirm();
}

/// Answers each question with the next reply until the operation is over; the questions, and how it ended.
#[track_caller]
fn until_over(app: &mut App, replies: &[Reply]) -> (OperationOutcome, Vec<QuestionView>) {
    let (mut replies, mut asked) = (replies.iter(), Vec::new());
    loop {
        match app.next() {
            Event::QuestionAsked { question } => {
                let (answer, for_all) = replies.next().unwrap_or_else(|| unreachable!("no reply to {question:?}"));
                app.engine().answer_question(question.id, *answer, *for_all, Vec::new()).unwrap();
                asked.push(*question);
            }
            Event::OperationFinished { outcome, .. } => {
                assert_eq!(replies.len(), 0, "a question that never came, after {asked:?}");
                return (outcome, asked);
            }
            _ => {}
        }
    }
}

#[track_caller]
fn copied(app: &mut App, replies: &[Reply]) -> OperationOutcome {
    begin(app);
    until_over(app, replies).0
}

/// As `copied`, cancelled while the phone has just taken its `nth` `operation` from now: it goes on only then.
#[track_caller]
fn cancelled_at(app: &mut App, phone: &FakePhone, (nth, operation): (usize, Op), replies: &[Reply]) -> OperationReport {
    let (reached, until_reached) = mpsc::channel();
    let (go_on, until_cancelled) = mpsc::channel::<()>();
    phone.when(operation, nth, move |_| {
        reached.send(()).unwrap();
        until_cancelled.recv_timeout(GUARD).unwrap();
    });
    begin(app);
    for reply in replies {
        let question = app.until_question();
        app.engine().answer_question(question.id, reply.0, reply.1, Vec::new()).unwrap();
    }
    until_reached.recv_timeout(GUARD).unwrap();
    app.engine().cancel_operation(running(app)).unwrap();
    go_on.send(()).unwrap();
    match until_over(app, &[]).0 {
        OperationOutcome::Cancelled { report } => report,
        other => unreachable!("{other:?}"),
    }
}

fn running(app: &App) -> OperationId {
    let started = app.seen.iter().rev().find_map(|event| match event {
        Event::OperationStarted { operation, .. } => Some(*operation),
        _ => None,
    });
    started.unwrap()
}

#[track_caller]
fn done(outcome: OperationOutcome) -> OperationReport {
    match outcome {
        OperationOutcome::Done { report } => report,
        other => unreachable!("{other:?}"),
    }
}

/// Why the run failed, and its report.
#[track_caller]
fn failed(outcome: OperationOutcome) -> (Text, OperationReport) {
    match outcome {
        OperationOutcome::Failed { reason, report } => (reason, report),
        other => unreachable!("{other:?}"),
    }
}

/// The path of `name` in the storage.
fn path(name: &str) -> TextArg {
    TextArg::Path(format!("/{name}"))
}

/// The line of `key` about `a.txt`.
fn line(kind: LineKind, key: CoreKey) -> ReportLine {
    ReportLine { kind, text: core_text(key).with("name", TextArg::Text("a.txt".to_owned())) }
}

/// The line of a part that may be left at `at`.
fn left(at: &str) -> ReportLine {
    let ReportLine { kind, text } = line(LineKind::Failed, REPORT_LEFT_UNFINISHED);
    ReportLine { kind, text: text.with("zone", TextArg::Text(ZONE.to_owned())).with("left", path(at)) }
}

/// The line of `item`, which is at one of two names.
fn either(item: &str, one: &str, other: &str) -> ReportLine {
    let text = core_text(REPORT_ONE_OF_TWO)
        .with("name", TextArg::Text(item.to_owned()))
        .with("zone", TextArg::Text(ZONE.to_owned()))
        .with("one", path(one))
        .with("other", path(other));
    ReportLine { kind: LineKind::Failed, text }
}

/// The line of an old file that is kept at `at`.
fn kept(at: &str) -> ReportLine {
    let ReportLine { kind, text } = line(LineKind::Failed, REPORT_KEPT_REPLACED);
    ReportLine { kind, text: text.with("kept", path(at)) }
}

/// The line of an old file that is gone while the new one was not written.
fn deleted_first() -> ReportLine {
    line(LineKind::Failed, REPORT_DELETED_FIRST)
}

fn changed() -> ReportLine {
    line(LineKind::Failed, REPORT_FAILED_CHANGED)
}

fn said(kind: LineKind, error: &ZoneError) -> ReportLine {
    ReportLine { kind, text: error.text("a.txt", ZONE) }
}

/// The requests that came and change a phone.
fn changes(phone: &FakePhone) -> Vec<(Op, Vec<u32>)> {
    let acts = [
        Op::SendObjectInfo,
        Op::SendObject,
        Op::SetPropertyValue,
        Op::DeleteObject,
        Op::MoveObject,
        Op::SendPartialObject,
        Op::TruncateObject,
        Op::BeginEditObject,
        Op::EndEditObject,
    ];
    let acts = phone.calls().into_iter().filter(|call| acts.contains(&call.operation));
    acts.map(|call| (call.operation, call.parameters)).collect()
}

fn deleted(phone: &FakePhone) -> Vec<(Op, Vec<u32>)> {
    changes(phone).into_iter().filter(|(operation, _)| *operation == Op::DeleteObject).collect()
}

/// The names in the storage, with the size of each file.
fn listed(phone: &FakePhone) -> Vec<(String, u64)> {
    phone.objects("Internal").into_iter().map(|object| (object.path, object.size.unwrap_or(0))).collect()
}

fn names(phone: &FakePhone) -> Vec<String> {
    listed(phone).into_iter().map(|(name, _)| name).collect()
}

#[track_caller]
fn handle_of(phone: &FakePhone, name: &str) -> u32 {
    phone.objects("Internal").into_iter().find(|object| object.path == name).unwrap().handle
}

fn content(phone: &FakePhone, name: &str) -> Option<Vec<u8>> {
    phone.content(&format!("Internal/{name}"))
}

/// The bytes of the Mac's `a.txt`.
fn source(app: &App) -> Vec<u8> {
    fs::read(app.home.join("a.txt")).unwrap()
}

/// The entry at `name` has no file from now on, as when an app deleted another case of its name.
fn lose_the_file(phone: &FakePhone, name: &str) {
    let other = name.to_uppercase();
    phone.add_second_entry(&format!("Internal/{name}"), &other);
    phone.remove_on_phone(&format!("Internal/{other}"));
}

/// `to` in the left panel and the phone `from` in the right one, whose copy goes to the left.
#[track_caller]
fn between(from: &FakePhone, to: &FakePhone) -> App {
    let mut app = App::start();
    app.bus.plug(from);
    app.bus.plug(to);
    let zones = app.until_phones(&["First — Internal", ZONE]);
    app.open(RIGHT, &zones[0], &[]);
    app.open(LEFT, &zones[1], &[]);
    app
}

fn first(nodes: &[Node<'_>]) -> FakePhone {
    FakePhone::new("First").with_storage("Internal", 1 << 30, 1 << 31, nodes)
}

mod negative {
    use super::*;

    /// With `a_development_build_never_changes_a_real_phone` the test that may never go: an app whose bus is the Mac's
    /// own reads a phone and sends it nothing that changes it.
    #[test]
    fn the_app_on_the_macs_own_bus_refuses_a_copy_to_a_phone() {
        let phone = phone(&[Node::File("his.jpg", 5)]);
        let real = |bus: &commander_testing::FakeUsbBus| Usb::Real(Arc::new(bus.clone()));
        let mut app = App::on(&[Node::File("sandbox/home/a.txt", 3)], real);
        app.bus.plug(&phone);
        let zone = app.until_phones(&[ZONE]).remove(0);
        app.open(LEFT, &zone, &[]);
        let (objects, before) = (phone.objects("Internal"), TreeSnapshot::take(app.root()).unwrap());
        let opened = app.bus.opened(&phone);

        app.point_at(RIGHT, "a.txt");
        app.run(RIGHT, "copy");
        let (outcome, asked) = until_over(&mut app, &[]);

        let reason = core_text(OPERATION_REFUSED_DEVELOPMENT).with("zone", TextArg::Text(ZONE.to_owned()));
        assert_eq!(outcome, OperationOutcome::Refused { reason });
        assert_eq!((asked, changes(&phone)), (Vec::new(), Vec::new()));
        assert_eq!((phone.objects("Internal"), app.bus.opened(&phone)), (objects, opened));
        assert_eq!(before.diff(&TreeSnapshot::take(app.root()).unwrap()), "");
        app.end(&phone);
    }

    #[test]
    fn a_cancel_while_sending_leaves_nothing_wire() {
        for renames in [true, false] {
            // Cancelled as the bytes are to come: of a Replace by two renames the old one was not touched yet.
            let phone = placing(renames, &[Node::File("a.txt", 5)]);
            let mut app = one_beside(&phone);
            let old = phone.objects("Internal");

            let report = cancelled_at(&mut app, &phone, (1, Op::SendObject), &replacing(renames));

            assert_eq!(report.items_done, 0);
            let cancelled = || vec![deleted_first(), line(LineKind::Failed, REPORT_FAILED_CANCELLED)];
            let said = if renames { Vec::new() } else { cancelled() };
            assert_eq!(report.lines, said, "{renames}");
            assert_eq!(phone.objects("Internal"), if renames { old } else { Vec::new() });
            app.end(&phone);
        }
    }

    #[test]
    fn what_is_not_surely_ours_is_never_removed_wire() {
        for renames in [true, false] {
            let phone = placing(renames, &[Node::File("a.txt", 5)]);
            let old = handle_of(&phone, "a.txt");
            let mut app = one_beside(&phone);
            phone.fail(Fault::NoCancel);
            phone.fail(Fault::KeepsPartial);

            let report = cancelled_at(&mut app, &phone, (1, Op::SendObject), &replacing(renames));

            let mut lines = vec![left(written_at(renames))];
            if !renames {
                lines.extend([deleted_first(), line(LineKind::Failed, REPORT_FAILED_CANCELLED)]);
            }
            assert_eq!(report.lines, lines, "{renames}");
            let of_the_old = if renames { Vec::new() } else { vec![(Op::DeleteObject, vec![old, 0])] };
            assert_eq!(deleted(&phone), of_the_old, "never by its name");
            if renames {
                assert_eq!(content(&phone, "a.txt").map(|bytes| bytes.len()), Some(5));
            }
            phone.forget_cues();
            app.end(&phone);
        }
    }

    #[test]
    fn an_unplug_while_sending_never_leaves_a_real_name_wire() {
        for renames in [true, false] {
            for bytes in [0, 1000] {
                let phone = placing(renames, &[Node::File("a.txt", 5)]);
                phone.fail(Fault::KeepsPartial);
                let mut app = beside(&phone, &[("a.txt", 5000)]);
                let old = content(&phone, "a.txt");
                phone.fail(Fault::UnplugAfter { operation: Op::SendObject, bytes });

                let (reason, report) = failed(copied(&mut app, &replacing(renames)));

                assert_eq!(reason, core_text(OPERATION_ZONE_GONE));
                let gone = said(LineKind::Failed, &ZoneError::Gone);
                let mut lines = vec![left(written_at(renames)), gone];
                lines.extend((!renames).then(|| line(LineKind::Failed, REPORT_DELETED_FIRST_UNKNOWN)));
                assert_eq!(report.lines, lines, "{renames}, {bytes}");
                assert_eq!(report.items_done, 0);
                if renames {
                    assert_eq!(content(&phone, "a.txt"), old);
                }
                phone.forget_cues();
                app.end(&phone);
            }
        }
    }

    #[test]
    fn a_short_object_never_replaces_wire() {
        // The phone has fewer bytes than it was sent, and says so; or an app wrote over the new file meanwhile.
        for is_ours in [true, false] {
            let phone = phone(&[Node::File("a.txt", 5)]);
            let mut app = one_beside(&phone);
            let old = content(&phone, "a.txt");
            if is_ours {
                phone.fail(Fault::KeepsPartial);
                phone.fail(Fault::Ends { operation: Op::SendObject, bytes: 2 });
            } else {
                phone.when(Op::SendObject, 1, |phone| {
                    let hidden = format!("Internal/{NEW}");
                    phone.when(Op::GetObjectInfo, 1, move |phone| phone.rewrite_on_phone(&hidden, 2));
                });
            }

            let report = done(copied(&mut app, &[REPLACE, SKIP]));

            let kind = if is_ours { "mtp-2007" } else { "not-as-sent" };
            let error = said(LineKind::Skipped, &ZoneError::Failed { kind: kind.to_owned() });
            // What is not surely ours stays, named.
            assert_eq!(report.lines, if is_ours { vec![error] } else { vec![left(NEW), error] });
            assert_eq!(deleted(&phone).len(), usize::from(is_ours));
            assert_eq!(names(&phone), if is_ours { vec!["a.txt"] } else { vec![NEW, "a.txt"] });
            assert_eq!(content(&phone, "a.txt"), old);
            app.end(&phone);
        }
    }

    #[test]
    fn a_short_object_after_the_delete_is_removed_and_said() {
        let phone = placing(false, &[Node::File("a.txt", 5)]);
        let mut app = one_beside(&phone);
        phone.fail(Fault::KeepsPartial);
        phone.fail(Fault::Ends { operation: Op::SendObject, bytes: 2 });

        let report = done(copied(&mut app, &[REPLACE, REPLACE, SKIP]));

        let error = said(LineKind::Failed, &ZoneError::Failed { kind: "mtp-2007".to_owned() });
        assert_eq!(report.lines, [deleted_first(), error]);
        assert_eq!((deleted(&phone).len(), names(&phone)), (2, Vec::new()));
        app.end(&phone);
    }

    #[test]
    fn an_unplug_between_the_renames_names_both_files_wire() {
        // As the old one is read under its hidden name, and as the second rename came.
        for at_the_rename in [false, true] {
            let phone = phone(&[Node::File("a.txt", 5)]);
            let mut app = one_beside(&phone);
            let (old, new) = (content(&phone, "a.txt"), source(&app));
            if at_the_rename {
                phone.fail_at(2, Fault::UnplugAfter { operation: Op::SetPropertyValue, bytes: 0 });
            } else {
                phone.when(Op::SetPropertyValue, 1, |phone| {
                    phone.fail(Fault::UnplugAfter { operation: Op::GetPartialObject64, bytes: 0 });
                });
            }

            let (reason, report) = failed(copied(&mut app, &[REPLACE]));

            // What was read under its name is said to be there; what was only sent for may be at either.
            let lines = if at_the_rename {
                vec![kept(OLD), either("a.txt", NEW, "a.txt")]
            } else {
                vec![either("a.txt", "a.txt", OLD), left(NEW)]
            };
            assert_eq!(reason, core_text(OPERATION_ZONE_GONE));
            assert_eq!((report.items_done, report.lines), (0, lines));
            assert_eq!(content(&phone, OLD), old);
            assert_eq!(content(&phone, NEW), Some(new));
            assert_eq!(deleted(&phone), []);
            app.end(&phone);
        }
    }

    #[test]
    fn a_refused_second_rename_gives_the_old_one_its_name_wire() {
        let phone = phone(&[Node::File("a.txt", 5)]);
        let (old, handle) = (content(&phone, "a.txt"), handle_of(&phone, "a.txt"));
        let mut app = one_beside(&phone);
        phone.fail_at(2, Fault::Refuse { operation: Op::SetPropertyValue, code: 0x200F });

        let report = done(copied(&mut app, &[REPLACE, SKIP]));

        assert_eq!(report.lines, [said(LineKind::Skipped, &ZoneError::PermissionDenied)]);
        assert_eq!((content(&phone, "a.txt"), handle_of(&phone, "a.txt")), (old, handle));
        assert_eq!(names(&phone), ["a.txt"]);
        let renamed: Vec<u32> = renames(&phone);
        let new = renamed[1];
        assert_eq!(renamed, [handle, new, handle]);
        assert_eq!(changes(&phone).last(), Some(&(Op::DeleteObject, vec![new, 0])), "the new one goes last");
        app.end(&phone);
    }

    /// The handles that were renamed, in order.
    fn renames(phone: &FakePhone) -> Vec<u32> {
        let sent = changes(phone).into_iter().filter(|(operation, _)| *operation == Op::SetPropertyValue);
        sent.map(|(_, parameters)| parameters[0]).collect()
    }

    /// `a.txt` copied over the old one, the file of `lost` gone right after rename number `nth`, before it is read.
    #[track_caller]
    fn with_a_lost_file(acts: LeftoverActs, nth: usize, lost: &'static str) -> (FakePhone, Vec<ReportLine>) {
        let phone = phone(&[Node::File("a.txt", 5)]).ignoring_case().with_leftover_acts(acts);
        let mut app = one_beside(&phone);
        phone.when(Op::SetPropertyValue, nth, move |phone| {
            phone.when(Op::GetPartialObject64, 1, move |phone| lose_the_file(phone, lost));
        });

        let report = done(copied(&mut app, &[REPLACE]));

        assert_eq!(report.items_done, 0);
        app.end(&phone);
        (phone, report.lines)
    }

    #[test]
    fn an_old_one_that_cannot_be_read_under_its_new_name_stops_the_item_wire() {
        for acts in [LeftoverActs::Refused, LeftoverActs::Done] {
            let (phone, lines) = with_a_lost_file(acts, 1, OLD);

            let is_back = acts == LeftoverActs::Done;
            // Also when its name is called given back: it is not read there either.
            assert_eq!(lines, [either("a.txt", "a.txt", OLD), changed()]);
            // The new one never took the name, and is gone.
            assert_eq!(names(&phone), [if is_back { "a.txt" } else { OLD }]);
            assert_eq!(deleted(&phone).len(), 1);
        }
    }

    #[test]
    fn a_later_file_never_lands_where_an_old_one_was_sent_wire() {
        // The rename that makes room is answered as done; then the phone lists the old name, and its file is not there:
        // it may lie at the new one.
        let phone = phone(&[Node::File("a", 5)]).ignoring_case();
        let mut app = beside(&phone, &[("a", 3), ("a (2)", 4)]);
        phone.when(Op::SetPropertyValue, 1, |phone| {
            phone.when(Op::GetObjectInfo, 1, |phone| {
                phone.rename_on_phone("Internal/a (2)", "a");
                lose_the_file(phone, "a");
            });
        });

        let report = done(copied(&mut app, &[(AnswerKey::RenameExisting, false)]));

        let named = |key, name: &str| {
            let text = core_text(key).with("name", TextArg::Text(name.to_owned()));
            ReportLine { kind: LineKind::Failed, text }
        };
        let lines =
            [either("a", "a", "a (2)"), named(REPORT_FAILED_CHANGED, "a"), named(REPORT_FAILED_EXISTS, "a (2)")];
        assert_eq!((report.items_done, &report.lines[..]), (0, &lines[..]));
        // Of the first file alone: nothing was sent for the second one.
        assert_eq!(changes(&phone).iter().filter(|(operation, _)| *operation == Op::SendObjectInfo).count(), 1);
        assert_eq!(names(&phone), ["a"]);
        app.end(&phone);
    }

    #[test]
    fn a_new_one_that_cannot_be_read_under_the_name_removes_nothing_wire() {
        for acts in [LeftoverActs::Refused, LeftoverActs::Done] {
            let (phone, lines) = with_a_lost_file(acts, 2, "a.txt");

            assert_eq!(lines, [kept("a (2).txt"), either("a.txt", NEW, "a.txt"), changed()]);
            assert_eq!(listed(&phone)[0], ("a (2).txt".to_owned(), 5));
            assert_eq!(content(&phone, "a (2).txt").map(|bytes| bytes.len()), Some(5), "the old one is whole");
            assert_eq!(deleted(&phone), []);
        }
    }

    #[test]
    fn an_announced_entry_is_cleaned_up_or_named_wire() {
        for renames in [true, false] {
            for leftover in [Leftover::StillListed, Leftover::Unknown, Leftover::Refused] {
                let phone = placing(renames, &[]).with_leftover(leftover);
                let mut app = one_beside(&phone);
                phone.fail(Fault::Refuse { operation: Op::SendObject, code: 0x200F });

                // At its real name it stands in the way of another try: none is offered. An entry of 0 bytes is handed
                // back as ours and its delete sent: called done, and it is listed on; or refused in words that may mean
                // "in part", so it is unknown and ends the run.
                let is_lost = leftover == Leftover::Refused;
                let is_asked = renames && !is_lost;
                let outcome = copied(&mut app, if is_asked { &[SKIP] } else { &[] });

                let report = if is_lost { failed(outcome).1 } else { done(outcome) };
                let kind = if is_asked { LineKind::Skipped } else { LineKind::Failed };
                let lines = [left(written_at(renames)), said(kind, &ZoneError::PermissionDenied)];
                assert_eq!(report.lines, lines, "{renames}, {leftover:?}");
                assert_eq!(deleted(&phone).len(), usize::from(leftover != Leftover::Unknown), "never twice");
                assert_eq!(names(&phone), [written_at(renames)]);
                app.end(&phone);
            }
        }
    }

    #[test]
    fn a_leftover_that_may_stand_for_an_old_file_is_never_deleted_wire() {
        for renames in [true, false] {
            let phone = placing(renames, &[]).ignoring_case();
            let mut app = beside(&phone, &[("a.txt", 3), ("b.txt", 2)]);
            phone.without_events();
            let hidden = written_at(renames);
            let other = hidden.to_uppercase();
            let his = other.clone();
            phone.when(Op::SendObjectInfo, 1, move |phone| phone.add_on_phone("Internal", Node::File(&his, 9)));
            phone.fail(Fault::Refuse { operation: Op::SendObject, code: 0x200F });

            let replies = if renames { vec![SKIP] } else { Vec::new() };
            let report = done(copied(&mut app, &replies));

            let kind = if renames { LineKind::Skipped } else { LineKind::Failed };
            assert_eq!(report.lines, [left(written_at(renames)), said(kind, &ZoneError::PermissionDenied)]);
            assert_eq!(deleted(&phone), []);
            // Only the name of the part is shut for the run.
            assert_eq!((report.items_done, content(&phone, "b.txt").map(|bytes| bytes.len())), (1, Some(2)));
            assert_eq!(content(&phone, &other).map(|bytes| bytes.len()), Some(9));
            app.end(&phone);
        }
    }

    #[test]
    fn what_the_phone_puts_elsewhere_is_named_and_gets_nothing() {
        for renames in [true, false] {
            for parent in [Some(1), None] {
                let phone = placing(renames, &[Node::File("sub/his.txt", 5)]);
                let mut app = beside(&phone, &[("new/a.txt", 3)]);
                // The folder: in another parent, or under a handle that is another item's.
                let handle = if parent.is_none() { Some(1) } else { None };
                phone.fail(Fault::PutsElsewhere { storage: None, parent, handle });

                let report = done(copied(&mut app, &[]));

                let named = |line: ReportLine| ReportLine {
                    text: line.text.with("name", TextArg::Text("new".to_owned())),
                    ..line
                };
                let error = ZoneError::Failed { kind: "put-elsewhere".to_owned() };
                assert_eq!(report.lines, [named(left("new")), named(said(LineKind::Failed, &error))]);
                assert_eq!(changes(&phone).len(), 1, "nothing is sent into it, and nothing deleted");
                assert_eq!(content(&phone, "sub/his.txt").map(|bytes| bytes.len()), Some(5));
                app.end(&phone);
            }
        }
    }

    #[test]
    fn a_full_phone_fails_the_item_before_it_sends_wire() {
        for renames in [true, false] {
            let phone = FakePhone::new("My phone").with_storage("Internal", 2, 100, &[]);
            let phone = if renames { phone } else { phone.without(Ability::Rename) };
            let mut app = beside(&phone, &[("a.txt", 3), ("b.txt", 2)]);

            let report = done(copied(&mut app, &[]));

            assert_eq!(report.lines, [said(LineKind::Failed, &ZoneError::NoSpace)]);
            assert_eq!((report.items_done, names(&phone)), (1, vec!["b.txt".to_owned()]));
            let announced = changes(&phone).into_iter().filter(|(operation, _)| *operation == Op::SendObjectInfo);
            assert_eq!(announced.count(), 1);
            app.end(&phone);
        }
    }

    /// `a.txt` is not copied over the old one, which has company: nothing is sent, nothing is asked twice, and the line
    /// is `key`'s.
    #[track_caller]
    fn never_replaced(build: impl Fn() -> FakePhone, key: CoreKey, other: &str) {
        for for_all in [false, true] {
            let phone = build();
            let objects = phone.objects("Internal");
            let contents = || {
                let paths = objects.iter().map(|object| object.path.as_str());
                paths.map(|path| content(&phone, path)).collect::<Vec<_>>()
            };
            let before = contents();
            let mut app = beside(&phone, &[("a.txt", 3), ("b.txt", 2)]);

            // The second one meets no name, so the first is asked "for all" too.
            let report = done(copied(&mut app, &[(AnswerKey::Replace, for_all)]));

            let ReportLine { kind, text } = line(LineKind::Skipped, key);
            let text = text.with("zone", TextArg::Text(ZONE.to_owned())).with("other", TextArg::Text(other.to_owned()));
            assert_eq!(report.lines.iter().find(|line| line.kind == kind), Some(&ReportLine { kind, text }));
            let mine: Vec<_> = objects.iter().map(|object| object.handle).collect();
            let touched = changes(&phone).into_iter().filter(|(operation, parameters)| {
                matches!(operation, Op::SetPropertyValue | Op::DeleteObject) && mine.contains(&parameters[0])
            });
            assert_eq!(touched.count(), 0);
            let announced = changes(&phone).iter().filter(|(operation, _)| *operation == Op::SendObjectInfo).count();
            assert_eq!(announced, 1, "`b.txt` alone");
            assert_eq!(contents(), before);
            app.end(&phone);
        }
    }

    #[test]
    fn one_of_two_entries_of_one_file_is_never_replaced_wire() {
        for renames in [true, false] {
            for leftover in [Leftover::StillListed, Leftover::Unknown, Leftover::Refused] {
                let build = || {
                    let phone = placing(renames, &[Node::File("a.txt", 5)]).like_the_first();
                    phone.with_leftover(leftover).with_second_entry("Internal/a.txt", "A.TXT")
                };
                never_replaced(build, REPORT_SKIPPED_ONE_FILE, "A.TXT");
            }
        }
    }

    #[test]
    fn one_of_two_twins_is_never_replaced_wire() {
        for renames in [true, false] {
            let build = || placing(renames, &[Node::File("a.txt", 5)]).with_twin("Internal/a.txt");
            never_replaced(build, REPORT_SKIPPED_TWIN, "a (2).txt");
        }
    }

    #[test]
    fn an_item_listed_under_a_number_is_never_replaced_wire() {
        for renames in [true, false] {
            let phone = placing(renames, &[Node::File("a.txt", 5)]).with_twin("Internal/a.txt");
            let mut app = beside(&phone, &[("a (2).txt", 3), ("a.txt", 4)]);
            // The one that had the name goes; the other keeps its number in the panel.
            phone.remove_on_phone("Internal/a.txt");
            let objects = phone.objects("Internal");

            let report = done(copied(&mut app, &[(AnswerKey::Replace, true)]));

            let text = core_text(REPORT_SKIPPED_NOT_ITS_NAME)
                .with("name", TextArg::Text("a (2).txt".to_owned()))
                .with("zone", TextArg::Text(ZONE.to_owned()));
            let skipped = ReportLine { kind: LineKind::Skipped, text };
            assert_eq!(report.lines, [skipped.clone(), skipped], "{renames}");
            assert_eq!((changes(&phone), phone.objects("Internal")), (Vec::new(), objects));
            app.end(&phone);
        }
    }

    #[test]
    fn company_that_comes_after_the_answer_stops_the_replacement_wire() {
        type Comes = fn(&FakePhone);
        let rows: [(Comes, CoreKey, &str); 2] = [
            (|phone| phone.add_second_entry("Internal/a.txt", "A.TXT"), REPORT_SKIPPED_ONE_FILE, "A.TXT"),
            (|phone| phone.add_twin("Internal/a.txt"), REPORT_SKIPPED_TWIN, "a (2).txt"),
        ];
        for renames in [true, false] {
            for (comes, key, other) in rows {
                let phone = placing(renames, &[Node::File("a.txt", 5)]).ignoring_case();
                let old = handle_of(&phone, "a.txt");
                let mut app = one_beside(&phone);
                if renames {
                    // The last question before it is renamed: it gives its first bytes.
                    phone.when(Op::GetPartialObject64, 1, comes);
                    begin(&mut app);
                } else {
                    begin(&mut app);
                    let question = app.until_question();
                    app.engine().answer_question(question.id, AnswerKey::Replace, false, Vec::new()).unwrap();
                    // While it is asked whether the old one may go.
                    let question = app.until_question();
                    comes(&phone);
                    app.engine().answer_question(question.id, AnswerKey::Replace, false, Vec::new()).unwrap();
                }
                let replies = if renames { &[REPLACE][..] } else { &[] };
                let report = done(until_over(&mut app, replies).0);

                let ReportLine { kind, text } = line(LineKind::Skipped, key);
                let text =
                    text.with("zone", TextArg::Text(ZONE.to_owned())).with("other", TextArg::Text(other.to_owned()));
                assert_eq!(report.lines, [ReportLine { kind, text }], "{renames}");
                let touched = changes(&phone).into_iter().filter(|(_, parameters)| parameters.first() == Some(&old));
                assert_eq!(touched.count(), 0);
                assert_eq!(names(&phone).len(), 2);
                assert_eq!(content(&phone, "a.txt").map(|bytes| bytes.len()), Some(5));
                app.end(&phone);
            }
        }
    }

    #[test]
    fn an_old_entry_without_its_file_costs_nothing_wire() {
        for renames in [true, false] {
            for (leftover, acts) in [
                (Leftover::StillListed, LeftoverActs::Refused),
                (Leftover::StillListed, LeftoverActs::Done),
                (Leftover::Refused, LeftoverActs::Refused),
            ] {
                let phone = placing(renames, &[Node::File("a.txt", 5)]).ignoring_case();
                let phone = phone.with_leftover(leftover).with_leftover_acts(acts);
                lose_the_file(&phone, "a.txt");
                let objects = phone.objects("Internal");
                let mut app = one_beside(&phone);

                let is_asked = renames && (leftover, acts) != (Leftover::StillListed, LeftoverActs::Done);
                let replies = [replacing(renames), if is_asked { vec![SKIP] } else { Vec::new() }].concat();
                let outcome = copied(&mut app, &replies);

                // Where it cannot rename the entry's delete is called done and it is listed on, or it is refused in
                // words that may mean "in part".
                let (report, text) = match (renames, leftover) {
                    (false, Leftover::Refused) => (failed(outcome).1, Some(ZoneError::Unconfirmed)),
                    _ => (done(outcome), None),
                };
                assert_eq!((report.items_done, report.lines.len()), (0, 1), "{renames}, {leftover:?}, {acts:?}");
                if let Some(error) = text {
                    assert_eq!(report.lines, [said(LineKind::Failed, &error)]);
                } else if !renames {
                    let ReportLine { kind, text } = line(LineKind::Failed, REPORT_FAILED_STILL_LISTED);
                    let text = text.with("zone", TextArg::Text(ZONE.to_owned()));
                    assert_eq!(report.lines, [ReportLine { kind, text }]);
                }
                assert_eq!(phone.objects("Internal"), objects, "the entry alone, as before");
                let sent = changes(&phone).iter().filter(|(operation, _)| *operation == Op::SendObject).count();
                assert_eq!(sent, usize::from(renames), "where it cannot rename nothing is written");
                assert!(!changes(&phone).iter().any(|(operation, _)| *operation == Op::SetPropertyValue));
                app.end(&phone);
            }
        }
    }

    #[test]
    fn a_source_without_its_file_replaces_nothing_wire() {
        for renames in [true, false] {
            for (leftover, acts) in [
                (Leftover::StillListed, LeftoverActs::Refused),
                (Leftover::StillListed, LeftoverActs::Done),
                (Leftover::Refused, LeftoverActs::Refused),
            ] {
                let from = first(&[Node::File("a.txt", 3)]).ignoring_case();
                let from = from.with_leftover(leftover).with_leftover_acts(acts);
                lose_the_file(&from, "a.txt");
                let to = placing(renames, &[Node::File("a.txt", 5)]);
                let (objects, bytes) = (to.objects("Internal"), content(&to, "a.txt"));
                let mut app = between(&from, &to);
                begin(&mut app);

                let mut lines = Vec::new();
                // Asked whether to try again only when its read was refused.
                let is_asked = acts == LeftoverActs::Refused;
                let replies = [replacing(renames), if is_asked { vec![SKIP] } else { Vec::new() }].concat();
                lines.extend(done(until_over(&mut app, &replies).0).lines);

                let of_the_source =
                    |kind, error: &ZoneError| ReportLine { kind, text: error.text("a.txt", "First — Internal") };
                // Its read is refused; or it is called done and gives nothing: told before anything is written only
                // where the old one would have to go first.
                let expected = match (acts, renames) {
                    (LeftoverActs::Refused, _) => {
                        let refused = ZoneError::Failed { kind: "mtp-2002".to_owned() };
                        of_the_source(LineKind::Skipped, &refused)
                    }
                    (LeftoverActs::Done, true) => changed(),
                    (LeftoverActs::Done, false) => of_the_source(LineKind::Skipped, &ZoneError::Changed),
                };
                assert_eq!(lines, [expected], "{renames}, {leftover:?}");
                assert_eq!(content(&to, "a.txt"), bytes);
                assert_eq!(to.objects("Internal"), objects);
                let touched: Vec<u32> = objects.iter().map(|object| object.handle).collect();
                let of_the_old = |(_, parameters): &(Op, Vec<u32>)| parameters.first() == Some(&touched[0]);
                assert!(!changes(&to).iter().any(of_the_old));
                app.end_all(&[&from, &to]);
            }
        }
    }

    #[test]
    fn a_replug_never_acts_on_an_old_handle_wire() {
        for renames in [true, false] {
            // After it the handle of `a.txt` is that of `0.txt`.
            let phone = placing(renames, &[Node::File("0.txt", 4), Node::File("a.txt", 5)]);
            let objects = || listed(&phone);
            let before = objects();
            let mut app = one_beside(&phone);
            begin(&mut app);
            let question = app.until_question();

            let other = app.replug_unseen(&phone, ZONE);
            app.engine().answer_question(question.id, AnswerKey::Replace, false, Vec::new()).unwrap();
            // Another one for all that is known: it is asked about again.
            let replies = if renames { vec![SKIP] } else { vec![REPLACE, SKIP] };
            let report = done(until_over(&mut app, &replies).0);

            assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED)], "{renames}");
            assert_eq!(objects(), before);
            assert!(!changes(&phone).iter().any(|(operation, _)| *operation == Op::SetPropertyValue));
            app.end_all(&[&phone, &other]);
        }
    }

    #[test]
    fn without_rename_nothing_is_deleted_before_its_question() {
        let phone = placing(false, &[Node::File("a.txt", 5)]);
        let objects = phone.objects("Internal");
        let mut app = one_beside(&phone);
        begin(&mut app);

        let (outcome, asked) = until_over(&mut app, &[REPLACE, SKIP]);

        assert_eq!(done(outcome).lines, [line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED)]);
        let title = asked[1].title.key().as_str();
        assert_eq!((title, asked[1].default), ("core.question.delete-first.title", AnswerKey::Skip));
        assert_eq!((changes(&phone), phone.objects("Internal")), (Vec::new(), objects));
        app.end(&phone);
    }

    #[test]
    fn the_first_phones_unplug_removes_the_part_on_the_second() {
        for renames in [true, false] {
            let from = first(&[Node::File("film.mp4", 3 * FIRST)]);
            let to = placing(renames, &[Node::File("film.mp4", 5)]);
            to.fail(Fault::KeepsPartial);
            let mut app = between(&from, &to);
            from.fail_at(2, Fault::UnplugAfter { operation: Op::GetPartialObject64, bytes: 1000 });

            let (reason, report) = failed(copied(&mut app, &replacing(renames)));

            assert_eq!(reason, core_text(OPERATION_ZONE_GONE));
            let gone = ZoneError::Gone.text("film.mp4", "First — Internal");
            let mut texts = vec![gone];
            // The first bytes were read before the old one went, the rest after it.
            let deleted = core_text(REPORT_DELETED_FIRST).with("name", TextArg::Text("film.mp4".to_owned()));
            texts.extend((!renames).then_some(deleted));
            let lines: Vec<_> = texts.into_iter().map(|text| ReportLine { kind: LineKind::Failed, text }).collect();
            assert_eq!(report.lines, lines, "{renames}");
            let whole = [("film.mp4".to_owned(), 5)];
            assert_eq!(listed(&to), if renames { &whole[..] } else { &[] });
            to.forget_cues();
            app.end_all(&[&from, &to]);
        }
    }

    #[test]
    fn another_case_of_a_name_is_asked_about_and_never_emptied() {
        for renames in [true, false] {
            let phone = placing(renames, &[Node::File("A.TXT", 5)]).ignoring_case();
            let old = content(&phone, "A.TXT");
            let mut app = one_beside(&phone);
            begin(&mut app);
            let (outcome, _) = until_over(&mut app, &[SKIP]);
            assert_eq!(done(outcome).lines, [line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED)]);
            assert_eq!((content(&phone, "A.TXT"), changes(&phone)), (old.clone(), Vec::new()));

            // Where it renames the old bytes are whole until the new ones were read.
            let before = old.clone();
            if renames {
                phone.when(Op::DeleteObject, 1, move |phone| {
                    assert_eq!(phone.content("Internal/.A.TXT.ccold-2-1"), before);
                });
            }
            begin(&mut app);
            let (outcome, _) = until_over(&mut app, &replacing(renames));
            assert_eq!(done(outcome).lines, []);
            assert_eq!(content(&phone, "a.txt"), Some(source(&app)));
            assert_eq!(names(&phone), ["a.txt"]);
            app.end(&phone);
        }
    }

    #[test]
    fn another_case_renamed_on_the_phone_after_the_panel_listed_it_is_asked_about() {
        for renames in [true, false] {
            let phone = placing(renames, &[Node::File("x.txt", 5)]).ignoring_case();
            let mut app = one_beside(&phone);
            // Its event never comes.
            phone.without_events();
            phone.rename_on_phone("Internal/x.txt", "A.TXT");
            let old = content(&phone, "A.TXT");

            let report = done(copied(&mut app, &[SKIP]));

            assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED)], "{renames}");
            assert_eq!((content(&phone, "A.TXT"), changes(&phone)), (old, Vec::new()));
            app.end(&phone);
        }
    }

    #[test]
    fn a_name_that_comes_as_the_new_one_is_announced_is_not_written_over() {
        // Where it cannot rename: the app's file comes after the look at the free name, as the send asks for the names.
        let phone = placing(false, &[Node::File("a.txt", 5)]);
        let mut app = one_beside(&phone);
        phone.when(Op::DeleteObject, 1, |phone| {
            phone.when(Op::GetObjectHandles, 2, |phone| phone.add_on_phone("Internal", Node::File("a.txt", 9)));
        });

        let report = done(copied(&mut app, &[REPLACE, REPLACE, SKIP]));

        assert_eq!(report.lines, [deleted_first(), line(LineKind::Failed, REPORT_SKIPPED_ANSWERED)]);
        assert_eq!(listed(&phone), [("a.txt".to_owned(), 9)]);
        assert!(!changes(&phone).iter().any(|(operation, _)| *operation == Op::SendObjectInfo));
        app.end(&phone);
    }
}

mod positive {
    use commander_core::{Kept, Metadata, QuestionBody, no_dates_note, only_content_note, zone_note};

    use super::*;

    type Call = (Op, Vec<u32>);

    /// What the run and the panels asked `phone` for. The thread of the phones asks for its one storage after a write
    /// whenever it gets its turn, always the list and then the storage: both are left out, and no question of ours.
    fn calls(phone: &FakePhone) -> Vec<Call> {
        let mut came = Vec::new();
        let mut is_of_the_list = false;
        for PhoneCall { operation, parameters, .. } in phone.calls() {
            let is_theirs = operation == Op::GetStorageIds || is_of_the_list && operation == Op::GetStorageInfo;
            is_of_the_list = operation == Op::GetStorageIds;
            if !is_theirs {
                came.push((operation, parameters));
            }
        }
        came
    }

    /// How much room there is.
    fn room() -> Call {
        (Op::GetStorageInfo, vec![STORAGE])
    }

    /// The names of the root are asked for.
    fn handles() -> Call {
        (Op::GetObjectHandles, vec![STORAGE, 0, ROOT])
    }

    fn info(handle: u32) -> Call {
        (Op::GetObjectInfo, vec![handle])
    }

    /// The first bytes of a file, 64 KiB at most.
    fn first_bytes(handle: u32) -> Call {
        (Op::GetPartialObject64, vec![handle, 0, 0, u32::try_from(FIRST).unwrap()])
    }

    fn rename(handle: u32) -> Call {
        (Op::SetPropertyValue, vec![handle, 0xDC07])
    }

    fn send() -> [Call; 2] {
        [(Op::SendObjectInfo, vec![STORAGE, ROOT]), (Op::SendObject, Vec::new())]
    }

    /// `came` is exactly `order`, and after it nothing but another listing of the folder.
    #[track_caller]
    fn came_in_order(came: &[Call], order: &[Call]) {
        assert_eq!(&came[..order.len().min(came.len())], order, "{came:#?}");
        let lists = [Op::GetObjectHandles, Op::GetObjectInfo, Op::GetStorageInfo];
        assert!(came[order.len()..].iter().all(|(operation, _)| lists.contains(operation)), "{came:?}");
    }

    #[test]
    fn a_replacement_deletes_only_after_the_new_size_was_read() {
        let phone = phone(&[Node::File("a.txt", 2 * FIRST)]);
        let (old, old_bytes) = (handle_of(&phone, "a.txt"), content(&phone, "a.txt"));
        let mut app = beside(&phone, &[("a.txt", 3 * FIRST)]);
        let new_bytes = Some(source(&app));
        // Each question is ours alone then, and none is repeated for an event.
        phone.without_events();
        // Which names the requests are about: what lies where as each act comes, and that both files are whole.
        for (operation, nth, old_at, new_at) in [
            (Op::SetPropertyValue, 1, "a.txt", NEW),
            (Op::SetPropertyValue, 2, OLD, NEW),
            (Op::DeleteObject, 1, OLD, "a.txt"),
        ] {
            let (old_bytes, new_bytes) = (old_bytes.clone(), new_bytes.clone());
            phone.when(operation, nth, move |phone| {
                assert_eq!(handle_of(phone, old_at), old, "{operation:?} {nth}");
                assert_eq!((content(phone, old_at), content(phone, new_at)), (old_bytes, new_bytes));
            });
        }
        begin(&mut app);
        let question = app.until_question();
        let planned = calls(&phone).len();
        app.engine().answer_question(question.id, AnswerKey::Replace, false, Vec::new()).unwrap();

        let report = done(until_over(&mut app, &[]).0);

        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert_eq!((names(&phone), content(&phone, "a.txt")), (vec!["a.txt".to_owned()], new_bytes));
        let new = handle_of(&phone, "a.txt");
        let order = [
            // 5 and 6: sent under the hidden name once the names were read, its size read back.
            &[room(), handles()][..],
            &send(),
            &[info(new)],
            // The new one is still itself, and the name for the old one is free.
            &[handles(), info(new), handles()],
            // r1: the old one gives its first bytes, and is the one answered about.
            &[info(old), first_bytes(old), handles(), info(old)],
            // r2, and read under its new name.
            &[info(old), handles(), rename(old), info(old)],
            &[handles(), info(old), info(old), first_bytes(old)],
            // r3, and the new one read under the real name.
            &[info(new), handles(), rename(new), info(new)],
            &[handles(), info(new), info(new), first_bytes(new)],
            // The new one is remembered; r5: the old one is looked at, and goes.
            &[handles(), info(new), handles(), info(old)],
            &[info(old), (Op::DeleteObject, vec![old, 0])],
            &[handles()],
        ];
        came_in_order(&calls(&phone)[planned..], &order.concat());
        let changed = [&send()[..], &[rename(old), rename(new), (Op::DeleteObject, vec![old, 0])]].concat();
        assert_eq!(changes(&phone), changed);
        app.end(&phone);
    }

    #[test]
    fn without_rename_the_old_one_is_deleted_then_the_new_one_sent() {
        let phone = placing(false, &[Node::File("a.txt", 5)]);
        let old = handle_of(&phone, "a.txt");
        let mut app = one_beside(&phone);
        phone.without_events();
        begin(&mut app);
        let question = app.until_question();
        app.engine().answer_question(question.id, AnswerKey::Replace, false, Vec::new()).unwrap();
        let question = app.until_question();
        assert_eq!(changes(&phone), []);
        let planned = calls(&phone).len();
        app.engine().answer_question(question.id, AnswerKey::Replace, false, Vec::new()).unwrap();

        let report = done(until_over(&mut app, &[]).0);

        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert_eq!(content(&phone, "a.txt"), Some(source(&app)));
        let new = handle_of(&phone, "a.txt");
        let order = [
            // d2: the room is asked before the delete. The Mac's file gives its first bytes before it.
            &[room()][..],
            // d4: the old one is the one answered about, and goes.
            &[handles(), info(old), info(old), (Op::DeleteObject, vec![old, 0])],
            // Its name is free, for the look and, beside the room, for the send.
            &[handles(), room(), handles()],
            &send(),
            &[info(new)],
            // The new one gives its first bytes under the name, then it counts.
            &[handles(), info(new), info(new), (Op::GetPartialObject64, vec![new, 0, 0, 3])],
            &[handles(), info(new)],
        ];
        came_in_order(&calls(&phone)[planned..], &order.concat());
        assert_eq!(changes(&phone), [&[(Op::DeleteObject, vec![old, 0])][..], &send()].concat());
        app.end(&phone);
    }

    #[test]
    fn between_two_phones_neither_waits_for_the_other() {
        for renames in [true, false] {
            // One that cannot read by blocks gives its file in a thread of ours that holds its turn.
            for in_blocks in [true, false] {
                let nodes = [Node::File("film.mp4", 3 * FIRST + 1), Node::File("sub/b.txt", 4)];
                let from = first(&nodes);
                let from = if in_blocks { from } else { from.without(Ability::PartialReads) };
                let to = placing(renames, &[Node::File("film.mp4", 5)]);
                let before = from.objects("Internal");
                let mut app = between(&from, &to);

                let report = done(copied(&mut app, &replacing(renames)));

                assert_eq!((report.items_done, report.lines), (2, Vec::new()), "{renames}, {in_blocks}");
                for name in ["film.mp4", "sub/b.txt"] {
                    assert_eq!(content(&to, name), content(&from, name), "{name}");
                }
                assert_eq!(names(&to), ["film.mp4", "sub", "sub/b.txt"]);
                assert_eq!((changes(&from), from.objects("Internal")), (Vec::new(), before));
                app.end_all(&[&from, &to]);
            }
        }
    }

    #[test]
    fn on_a_phone_like_the_first_the_first_copy_reports_the_date_and_the_second_question_says_it() {
        let phone = phone(&[]).like_the_first();
        let mut app = one_beside(&phone);
        let notes = |question: &QuestionView| match &question.body {
            QuestionBody::Transfer { notes, .. } => notes.clone(),
            other => unreachable!("{other:?}"),
        };

        app.point_at(RIGHT, "a.txt");
        app.run(RIGHT, "copy");
        let question = app.until_question();
        // Nothing is known of the dates yet, so nothing is said of them.
        assert_eq!(notes(&question), [zone_note(ZONE), only_content_note(ZONE)]);
        app.answer(&question);
        let report = done(until_over(&mut app, &[]).0);

        let text = Kept::Partly { lost: vec![Metadata::Modified] }.text("a.txt").unwrap();
        assert_eq!((report.items_done, report.lines), (1, vec![ReportLine { kind: LineKind::KeptPartly, text }]));
        assert_eq!(content(&phone, "a.txt"), Some(source(&app)));

        app.run(RIGHT, "copy");
        let question = app.until_question();
        assert_eq!(notes(&question)[..2], [zone_note(ZONE), no_dates_note(ZONE)]);
        app.engine().answer_question(question.id, AnswerKey::Cancel, false, Vec::new()).unwrap();
        until_over(&mut app, &[]);
        app.end(&phone);
    }
}
