//! A copy from a phone into the sandbox's home, in the composed app: what comes of it when the phone goes, falls silent
//! or changes meanwhile, and what the phone is asked for.

use std::fs;
use std::time::Instant;

use commander_core::{
    LineKind, OperationOutcome, OperationReport, PanelId, REPORT_FAILED_CHANGED, ReportLine, SelectRequest, Text,
    TextArg, core_text,
};
use commander_testing::{FakePhone, Node, PhoneOperation as Op};

use super::support::App;
use crate::support::GUARD;

const LEFT: PanelId = PanelId::Left;
const ZONE: &str = "My phone — Internal";
/// The first storage of a fake phone.
const STORAGE: u32 = 0x0001_0001;

/// What a file's first question for bytes asks, and then each.
const FIRST: u64 = 64 * 1024;
const BLOCK: u64 = 4 * 1024 * 1024;

fn phone(nodes: &[Node<'_>]) -> FakePhone {
    FakePhone::new("My phone").with_storage("Internal", 1 << 30, 1 << 31, nodes)
}

/// The app with `phone` in the left panel and the sandbox's home, which holds `a.txt`, in the right one.
#[track_caller]
fn beside(phone: &FakePhone) -> App {
    let mut app = App::start();
    app.bus.plug(phone);
    let zone = app.until_phones(&[ZONE]).remove(0);
    app.open(LEFT, &zone, &[]);
    app
}

/// Copies `name` from the phone and answers the question with yes.
#[track_caller]
fn copied(app: &mut App, name: &str) -> OperationOutcome {
    app.point_at(LEFT, name);
    app.run(LEFT, "copy");
    app.confirm();
    app.until_finished()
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

fn line(kind: LineKind, text: Text, name: &str) -> ReportLine {
    ReportLine { kind, text: text.with("name", TextArg::Text(name.to_owned())) }
}

/// Ends the app, then asks the phone whether all was kept and whether nothing that came was to change it.
#[track_caller]
fn end(app: App, phones: &[&FakePhone]) {
    app.end_all(phones);
    let only_read = [
        Op::GetDeviceInfo,
        Op::OpenSession,
        Op::CloseSession,
        Op::GetStorageIds,
        Op::GetStorageInfo,
        Op::GetObjectHandles,
        Op::GetObjectInfo,
        Op::GetPropertyValue,
        Op::GetPropertyList,
        Op::GetPartialObject64,
    ];
    for phone in phones {
        let came = operations(phone);
        assert!(came.iter().all(|operation| only_read.contains(operation)), "{came:?}");
    }
}

/// What came, without the handles and the places.
fn operations(phone: &FakePhone) -> Vec<Op> {
    phone.calls().iter().map(|call| call.operation).collect()
}

mod negative {
    use commander_core::{OPERATION_ZONE_GONE, REPORT_FAILED_GONE, REPORT_SKIPPED_CHANGED, SourceError, ZoneError};
    use commander_testing::Fault;

    use super::*;

    #[test]
    fn unplugged_while_reading_leaves_no_file_on_the_mac() {
        let phone = phone(&[Node::File("film.mp4", FIRST + BLOCK)]);
        let mut app = beside(&phone);
        phone.fail_at(2, Fault::UnplugAfter { operation: Op::GetPartialObject64, bytes: 1000 });

        let (reason, report) = failed(copied(&mut app, "film.mp4"));

        assert_eq!(reason, core_text(OPERATION_ZONE_GONE));
        assert_eq!(report.lines, [line(LineKind::Failed, core_text(REPORT_FAILED_GONE), "film.mp4")]);
        assert_eq!((report.items_done, report.bytes_done.get()), (0, 0));
        assert_eq!(app.names_at_home(), ["a.txt"]);
        end(app, &[&phone]);
    }

    #[test]
    fn a_silent_phone_leaves_no_file_on_the_mac() {
        let phone = phone(&[Node::File("film.mp4", FIRST + BLOCK)]);
        let mut app = beside(&phone);
        phone.fail_at(2, Fault::Silent { operation: Op::GetPartialObject64 });

        let (reason, report) = failed(copied(&mut app, "film.mp4"));

        // A phone that fell silent loses the zones of its storages too; when that is heard first, the engine says so.
        let words = [Text::new(SourceError::Silent.text()), core_text(OPERATION_ZONE_GONE)];
        assert!(words.contains(&reason), "{reason:?}");
        let text = ZoneError::Silent.text("film.mp4", ZONE);
        assert_eq!(report.lines, [ReportLine { kind: LineKind::Failed, text }]);
        assert_eq!(app.names_at_home(), ["a.txt"]);
        end(app, &[&phone]);
    }

    #[test]
    fn a_replug_in_the_question_skips_the_item() {
        let phone = phone(&[Node::File("0.jpg", 3), Node::File("a.jpg", 3), Node::File("b.jpg", 3)]);
        let mut app = beside(&phone);
        let handles = || phone.objects("Internal").iter().map(|object| object.handle).collect::<Vec<_>>();
        let before = handles();
        app.point_at(LEFT, "a.jpg");
        app.run(LEFT, "copy");
        let question = app.until_question();

        let other = app.replug_unseen(&phone, ZONE);
        assert_eq!(handles()[0], before[1], "the old handle is another file");
        app.answer(&question);

        let report = done(app.until_finished());
        assert_eq!(report.lines, [line(LineKind::Skipped, core_text(REPORT_SKIPPED_CHANGED), "a.jpg")]);
        assert_eq!(app.names_at_home(), ["a.txt"]);
        assert!(!operations(&phone).contains(&Op::GetPartialObject64), "of no file a byte was asked");
        end(app, &[&phone, &other]);
    }

    #[test]
    fn a_source_cut_behind_the_offset_never_takes_its_name() {
        let phone = phone(&[Node::File("film.mp4", FIRST + 100)]).ignoring_case();
        let mut app = beside(&phone);
        // The short one takes its place on such a storage; from behind its end the phone gives zeros, as many as asked.
        phone.when(Op::GetPartialObject64, 2, |phone| phone.add_on_phone("Internal", Node::File("FILM.mp4", 100)));

        let report = done(copied(&mut app, "film.mp4"));

        assert_eq!(report.lines, [line(LineKind::Failed, core_text(REPORT_FAILED_CHANGED), "film.mp4")]);
        let blocks = operations(&phone).into_iter().filter(|operation| *operation == Op::GetPartialObject64);
        assert_eq!(blocks.count(), 2, "every byte asked for came");
        assert_eq!(app.names_at_home(), ["a.txt"]);
        end(app, &[&phone]);
    }

    /// What a copy keeps the session for: opened anew in its middle, every item of it would be `Changed`.
    #[test]
    fn events_that_fail_in_the_middle_of_a_copy_do_not_end_it() {
        for in_the_question in [true, false] {
            let phone = phone(&[Node::File("film.mp4", FIRST + BLOCK)]);
            let mut app = beside(&phone);
            let reopened = phone.hold_at(Op::OpenSession);
            if !in_the_question {
                phone.when(Op::GetPartialObject64, 2, fail_the_events);
            }
            app.point_at(LEFT, "film.mp4");
            app.run(LEFT, "copy");
            let question = app.until_question();
            if in_the_question {
                fail_the_events(&phone);
            }
            app.answer(&question);

            let report = done(app.until_finished());

            assert_eq!((report.items_done, report.lines), (1, Vec::new()), "{in_the_question}");
            let copy = fs::read(app.home.join("film.mp4")).unwrap();
            assert_eq!(Some(copy), phone.content("Internal/film.mp4"));
            assert!(reopened.wait_until_reached(), "it is opened anew once nobody works with it");
            let reads = |operation: &Op| *operation == Op::GetPartialObject64;
            let calls = operations(&phone);
            let (last_read, opening) =
                (calls.iter().rposition(reads), calls.iter().rposition(|call| *call == Op::OpenSession));
            assert!(last_read < opening, "and not before: {calls:?}");
            reopened.open();
            end(app, &[&phone]);
        }
    }

    /// The events fail, and the thread that hears them knows it.
    fn fail_the_events(phone: &FakePhone) {
        phone.fail_events();
        let end = Instant::now() + GUARD;
        while phone.unused_cues().iter().any(|cue| cue.starts_with("fail_events")) {
            assert!(Instant::now() < end, "nobody waited for an event within the guard");
            std::thread::yield_now();
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn two_equal_names_are_two_files_on_the_mac() {
        let phone = phone(&[Node::File("a.jpg", 3)]).with_twin("Internal/a.jpg");
        let mut app = beside(&phone);
        app.engine().select(LEFT, SelectRequest::All).unwrap();
        app.run(LEFT, "copy");
        app.confirm();

        let report = done(app.until_finished());

        assert_eq!((report.items_done, report.lines), (2, Vec::new()));
        assert_eq!(app.names_at_home(), ["a (2).jpg", "a.jpg", "a.txt"]);
        // The twin of the fake is 7 bytes long.
        let size = |name: &str| fs::metadata(app.home.join(name)).unwrap().len();
        assert_eq!((size("a.jpg"), size("a (2).jpg")), (3, 7));
        end(app, &[&phone]);
    }

    #[test]
    fn a_copy_sends_nothing_that_changes_the_phone() {
        // Another file before it and one after: no request is about them.
        let nodes = [Node::File("a.mp4", 5), Node::File("film.mp4", FIRST + BLOCK + 10), Node::File("z.mp4", 5)];
        let phone = phone(&nodes);
        let mut app = beside(&phone);
        let objects = phone.objects("Internal");
        app.point_at(LEFT, "film.mp4");
        app.run(LEFT, "copy");
        let question = app.until_question();
        // The plan read too; what it and the panel asked for so far is looked at by `end`.
        let planned = phone.calls().len();
        app.answer(&question);

        let report = done(app.until_finished());

        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        let copy = fs::read(app.home.join("film.mp4")).unwrap();
        assert_eq!(Some(copy), phone.content("Internal/film.mp4"));
        let film = objects.iter().find(|object| object.path.ends_with("film.mp4")).unwrap().handle;
        let handles = (Op::GetObjectHandles, vec![STORAGE, 0, u32::MAX]);
        let info = || (Op::GetObjectInfo, vec![film]);
        // From which byte on, its low half and its high one, and how many.
        let block = |from: u64, most: u64| {
            let [from, most] = [from, most].map(|number| u32::try_from(number).unwrap());
            (Op::GetPartialObject64, vec![film, from, 0, most])
        };
        let order = vec![
            // Act 2, `open`, the blocks, act 8.
            handles.clone(),
            info(),
            info(),
            block(0, FIRST),
            block(FIRST, BLOCK),
            block(FIRST + BLOCK, 10),
            handles,
            info(),
        ];
        let came: Vec<_> =
            phone.calls().split_off(planned).into_iter().map(|call| (call.operation, call.parameters)).collect();
        assert_eq!(came[..order.len()], order);
        // The folder may be listed again after the run.
        assert!(came[order.len()..].iter().all(|(operation, _)| *operation != Op::GetPartialObject64));
        assert_eq!(phone.objects("Internal"), objects);
        end(app, &[&phone]);
    }
}
