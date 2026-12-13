//! Moves between the Mac and a phone and between two phones, in the composed app: what is asked of each side and in
//! which order, and that the file is somewhere whole whatever request the phone is lost at.

mod by_a_copy;
mod replacement;
mod within;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use commander_app::Usb;
use commander_core::{
    AnswerKey, CoreKey, Event, LineKind, OPERATION_REFUSED_DEVELOPMENT, OPERATION_ZONE_GONE, OperationOutcome,
    OperationReport, PanelId, QUESTION_CONFLICT_TITLE, QUESTION_DELETE_FIRST_TITLE, QUESTION_ERROR_TITLE,
    QUESTION_MOVE_TITLE, REPORT_DELETED_FIRST, REPORT_DELETED_FIRST_UNKNOWN, REPORT_FAILED_CHANGED,
    REPORT_KEPT_SOURCE_NOT_REMOVED, REPORT_ONE_FILE_TAKEN, REPORT_UNKNOWN, REPORT_WHY_GONE, ReportLine, SelectRequest,
    SettingUpdate, SettingValue, TextArg, ZoneError, core_text,
};
use commander_testing::{
    Ability, FakePhone, Fault, Leftover, LeftoverActs, Node, PhoneCall, PhoneOperation as Op, TreeSnapshot,
};

use super::support::{App, file_calls};

const LEFT: PanelId = PanelId::Left;
const RIGHT: PanelId = PanelId::Right;
const FIRST_ZONE: &str = "First — Internal";
const ZONE: &str = "My phone — Internal";
/// The first storage of a fake phone.
const STORAGE: u32 = 0x0001_0001;

/// What a file's first question for bytes asks, and then each.
const FIRST: u64 = 64 * 1024;
const BLOCK: u64 = 4 * 1024 * 1024;

/// More than is read for a proof, and so two blocks.
const SIZE: u64 = FIRST + 1000;

/// A phone whose items are moved.
fn first(nodes: &[Node<'_>]) -> FakePhone {
    FakePhone::new("First").with_storage("Internal", 1 << 30, 1 << 31, nodes)
}

/// A phone that is a destination, which renames or cannot.
fn second(renames: bool, nodes: &[Node<'_>]) -> FakePhone {
    let phone = FakePhone::new("My phone").with_storage("Internal", 1 << 30, 1 << 31, nodes);
    if renames { phone } else { phone.without(Ability::Rename) }
}

/// The sandbox's home with these files in the left panel, the root of `phone` in the right one.
#[track_caller]
fn beside_the_mac(phone: &FakePhone, zone: &str, home: &[(&str, u64)]) -> App {
    let below: Vec<(String, u64)> = home.iter().map(|(name, size)| (format!("sandbox/home/{name}"), *size)).collect();
    let files = below.iter().map(|(path, size)| Node::File(path, *size));
    let mut app = App::with(&[Node::Folder("sandbox/home")].into_iter().chain(files).collect::<Vec<_>>());
    app.bus.plug(phone);
    let zone = app.until_phones(&[zone]).remove(0);
    app.open(RIGHT, &zone, &[]);
    app
}

/// `to` in the left panel and `from` in the right one.
#[track_caller]
fn between(from: &FakePhone, to: &FakePhone) -> App {
    let mut app = App::start();
    app.bus.plug(from);
    app.bus.plug(to);
    let zones = app.until_phones(&[FIRST_ZONE, ZONE]);
    app.open(RIGHT, &zones[0], &[]);
    app.open(LEFT, &zones[1], &[]);
    app
}

/// Moves `name` from `panel` to the other one and waits for the question of the move.
#[track_caller]
fn asked(app: &mut App, panel: PanelId, name: &str) -> Box<commander_core::QuestionView> {
    app.point_at(panel, name);
    app.run(panel, "move");
    let question = app.until_question();
    assert_eq!(question.title.key().as_str(), QUESTION_MOVE_TITLE.as_str());
    question
}

/// As `asked`, and the question is answered with yes.
#[track_caller]
fn moved(app: &mut App, panel: PanelId, name: &str) -> OperationOutcome {
    let question = asked(app, panel, name);
    app.answer(&question);
    app.until_finished()
}

#[track_caller]
fn done(outcome: OperationOutcome) -> OperationReport {
    match outcome {
        OperationOutcome::Done { report } => report,
        other => unreachable!("{other:?}"),
    }
}

/// The report of a run, however it ended.
#[track_caller]
fn report_of(outcome: OperationOutcome) -> OperationReport {
    match outcome {
        OperationOutcome::Done { report }
        | OperationOutcome::Cancelled { report }
        | OperationOutcome::Failed { report, .. } => report,
        other @ OperationOutcome::Refused { .. } => unreachable!("{other:?}"),
    }
}

fn line(kind: LineKind, key: CoreKey, name: &str) -> ReportLine {
    ReportLine { kind, text: core_text(key).with("name", TextArg::Text(name.to_owned())) }
}

fn failed(error: &ZoneError, name: &str, zone: &str) -> ReportLine {
    ReportLine { kind: LineKind::Failed, text: error.text(name, zone) }
}

fn content(phone: &FakePhone, name: &str) -> Option<Vec<u8>> {
    phone.content(&format!("Internal/{name}"))
}

fn names(phone: &FakePhone) -> Vec<String> {
    phone.objects("Internal").into_iter().map(|object| object.path).collect()
}

#[track_caller]
fn handle_of(phone: &FakePhone, name: &str) -> u32 {
    phone.objects("Internal").into_iter().find(|object| object.path == name).unwrap().handle
}

fn at_home(app: &App, name: &str) -> Option<Vec<u8>> {
    fs::read(app.home.join(name)).ok()
}

/// The entry at `name` has no file from now on, as when an app deleted another case of its name.
fn lose_the_file(phone: &FakePhone, name: &str) {
    let other = name.to_uppercase();
    phone.add_second_entry(&format!("Internal/{name}"), &other);
    phone.remove_on_phone(&format!("Internal/{other}"));
}

fn deletes(phone: &FakePhone) -> Vec<u32> {
    phone.calls().iter().filter(|call| call.operation == Op::DeleteObject).map(|call| call.parameters[0]).collect()
}

mod negative {
    use super::*;

    /// The app on the Mac's own bus removes nothing from a phone: a move from one and to one are refused unasked.
    #[test]
    fn the_app_on_the_macs_own_bus_refuses_a_move_of_a_phones_item() {
        let phone = first(&[Node::File("his.jpg", 5)]);
        let real = |bus: &commander_testing::FakeUsbBus| Usb::Real(Arc::new(bus.clone()));
        let mut app = App::on(&[Node::File("sandbox/home/a.txt", 3)], real);
        app.bus.plug(&phone);
        let zone = app.until_phones(&[FIRST_ZONE]).remove(0);
        app.open(RIGHT, &zone, &[]);
        let (objects, before) = (phone.objects("Internal"), TreeSnapshot::take(app.root()).unwrap());

        for (panel, name) in [(RIGHT, "his.jpg"), (LEFT, "a.txt")] {
            app.point_at(panel, name);
            app.run(panel, "move");
            let outcome = app.until_finished();

            let reason = core_text(OPERATION_REFUSED_DEVELOPMENT).with("zone", TextArg::Text(FIRST_ZONE.to_owned()));
            assert_eq!(outcome, OperationOutcome::Refused { reason });
        }

        assert!(!app.seen.iter().any(|event| matches!(event, Event::QuestionAsked { .. })));
        assert!(phone.calls().iter().all(|call| call.operation != Op::GetPartialObject64));
        assert_eq!((phone.objects("Internal"), deletes(&phone)), (objects, Vec::new()));
        assert_eq!(before.diff(&TreeSnapshot::take(app.root()).unwrap()), "");
        app.end(&phone);
    }

    #[test]
    fn an_unplug_before_the_removal_keeps_both_wire() {
        let phone = first(&[Node::File("film.mp4", SIZE)]);
        let mut app = beside_the_mac(&phone, FIRST_ZONE, &[]);
        let question = asked(&mut app, RIGHT, "film.mp4");
        // The second read of its bytes is the last one; then it is looked at twice, the second time to let it go.
        phone.when(Op::GetPartialObject64, 2, |phone| {
            phone.fail_at(2, Fault::UnplugAfter { operation: Op::GetObjectInfo, bytes: 0 });
        });
        app.answer(&question);

        let OperationOutcome::Failed { reason, report } = app.until_finished() else { unreachable!() };

        assert_eq!(reason, core_text(OPERATION_ZONE_GONE));
        // Nothing was removed: the copy is whole, and the original is on the phone.
        let mut kept = line(LineKind::Failed, REPORT_KEPT_SOURCE_NOT_REMOVED, "film.mp4");
        kept.text = kept.text.with("why", TextArg::List(vec![core_text(REPORT_WHY_GONE)]));
        assert_eq!((report.items_done, report.lines), (0, vec![kept]));
        assert_eq!(at_home(&app, "film.mp4"), content(&phone, "film.mp4"));
        assert_eq!((names(&phone), deletes(&phone)), (vec!["film.mp4".to_owned()], Vec::new()));
        app.end(&phone);
    }

    #[test]
    fn a_copy_that_cannot_be_read_in_its_place_keeps_the_source_wire() {
        for renames in [true, false] {
            for acts in [LeftoverActs::Refused, LeftoverActs::Done] {
                let from = first(&[Node::File("a.txt", 3)]);
                let to = second(renames, &[]).ignoring_case().with_leftover_acts(acts);
                let mut app = between(&from, &to);
                // It was read in its place once, and its file goes before it is read for the removal.
                to.when(Op::GetPartialObject64, 2, |phone| lose_the_file(phone, "a.txt"));

                let report = done(moved(&mut app, RIGHT, "a.txt"));

                assert_eq!(
                    report.lines,
                    [line(LineKind::Failed, REPORT_FAILED_CHANGED, "a.txt")],
                    "{renames} {acts:?}"
                );
                assert_eq!(report.items_done, 0);
                assert_eq!(content(&from, "a.txt").map(|bytes| bytes.len()), Some(3));
                assert_eq!(deletes(&from), Vec::<u32>::new());
                app.end_all(&[&from, &to]);
            }
        }
    }

    #[test]
    fn a_replug_of_the_other_phone_before_the_removal_never_loses_the_file() {
        // As the copy is sent, as it is read under its name, and as it is read once more for the removal.
        for renames in [true, false] {
            for (operation, nth) in [(Op::SendObject, 1), (Op::GetPartialObject64, 1), (Op::GetPartialObject64, 2)] {
                let (from, to) = (first(&[Node::File("a.txt", 3)]), second(renames, &[]));
                let bytes = content(&from, "a.txt");
                let mut app = between(&from, &to);
                to.when(operation, nth, |phone| phone.bus().unwrap().replug(phone));

                let report = report_of(moved(&mut app, RIGHT, "a.txt"));

                let what = format!("{renames} {operation:?} {nth}: {:?}", report.lines);
                assert_eq!((report.items_done, deletes(&from)), (0, Vec::new()), "{what}");
                assert_eq!(content(&from, "a.txt"), bytes, "{what}");
                app.end_all(&[&from, &to]);
            }
        }
    }

    #[test]
    fn two_handles_of_one_file_moved_to_the_mac_lose_no_byte() {
        for leftover in [Leftover::StillListed, Leftover::Unknown, Leftover::Refused] {
            let phone = first(&[Node::File("a.txt", 5)]).like_the_first().with_leftover(leftover);
            let phone = phone.with_second_entry("Internal/a.txt", "B.TXT");
            let bytes = content(&phone, "a.txt");
            let mut app = beside_the_mac(&phone, FIRST_ZONE, &[]);
            app.engine().select(RIGHT, SelectRequest::All).unwrap();
            app.run(RIGHT, "move");
            let question = app.until_question();
            app.answer(&question);

            let report = report_of(until_over(&mut app, AnswerKey::Skip));

            assert_eq!(at_home(&app, "a.txt"), bytes, "{leftover:?}");
            assert_eq!(report.done, [Path::new("/a.txt")], "{leftover:?}");
            assert_eq!(report.lines.len(), 1, "{:?}", report.lines);
            assert!(format!("{:?}", report.lines[0]).contains("B.TXT"), "{:?}", report.lines);
            assert_eq!(at_home(&app, "B.TXT"), None, "{leftover:?}");
            app.end(&phone);
        }
    }

    #[test]
    fn with_the_confirmation_off_it_is_said_in_the_report() {
        let phone = first(&[Node::File("a.txt", 5)]).like_the_first().with_second_entry("Internal/a.txt", "A.TXT");
        let bytes = content(&phone, "a.txt");
        let mut app = beside_the_mac(&phone, FIRST_ZONE, &[]);
        let update = SettingUpdate { key: "core.confirm.move".to_owned(), value: SettingValue::Toggle(false) };
        app.engine().update_setting(update).unwrap();

        app.point_at(RIGHT, "a.txt");
        app.run(RIGHT, "move");
        let report = done(app.until_finished());

        assert!(!app.seen.iter().any(|event| matches!(event, Event::QuestionAsked { .. })));
        let text = core_text(REPORT_ONE_FILE_TAKEN)
            .with("name", TextArg::Text("a.txt".to_owned()))
            .with("other", TextArg::Text("A.TXT".to_owned()))
            .with("zone", TextArg::Text(FIRST_ZONE.to_owned()));
        assert_eq!((report.items_done, report.lines), (1, vec![ReportLine { kind: LineKind::Note, text }]));
        assert_eq!(at_home(&app, "a.txt"), bytes);
        app.end(&phone);
    }

    type Call = (Op, Vec<u32>);

    /// What came to `phone` after the first `planned` calls, without the questions about its storages.
    fn since(phone: &FakePhone, planned: usize) -> Vec<Call> {
        let of = |PhoneCall { operation, parameters, .. }: PhoneCall| (operation, parameters);
        file_calls(phone).split_off(planned).into_iter().map(of).collect()
    }

    fn handles() -> Call {
        (Op::GetObjectHandles, vec![STORAGE, 0, u32::MAX])
    }

    fn info(handle: u32) -> Call {
        (Op::GetObjectInfo, vec![handle])
    }

    /// `most` bytes from `from` on.
    fn block(handle: u32, from: u64, most: u64) -> Call {
        let [from, most] = [from, most].map(|number| u32::try_from(number).unwrap());
        (Op::GetPartialObject64, vec![handle, from, 0, most])
    }

    #[test]
    fn a_move_to_the_mac_deletes_after_the_file_is_whole() {
        let phone = first(&[Node::File("film.mp4", FIRST + BLOCK + 10)]);
        let (bytes, film) = (content(&phone, "film.mp4"), handle_of(&phone, "film.mp4"));
        let mut app = beside_the_mac(&phone, FIRST_ZONE, &[]);
        // Each question is ours alone then, and none is repeated for an event.
        phone.without_events();
        let question = asked(&mut app, RIGHT, "film.mp4");
        let planned = file_calls(&phone).len();
        let (at, whole) = (app.home.clone(), bytes.clone());
        phone.when(Op::DeleteObject, 1, move |_| {
            assert_eq!(fs::read(at.join("film.mp4")).ok(), whole);
            let names = fs::read_dir(&at).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap());
            assert!(names.into_iter().all(|name| !name.contains(".ccpart-")), "nothing hidden is beside it");
        });
        app.answer(&question);

        let report = done(app.until_finished());

        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert_eq!((at_home(&app, "film.mp4"), names(&phone)), (bytes, Vec::new()));
        let order = [
            // Act 2, `open`, the blocks, act 8.
            vec![handles(), info(film), info(film)],
            vec![block(film, 0, FIRST), block(film, FIRST, BLOCK), block(film, FIRST + BLOCK, 10)],
            vec![handles(), info(film)],
            // m4; m5, its check and the delete; whether it is listed on.
            vec![handles(), info(film)],
            vec![info(film), (Op::DeleteObject, vec![film, 0])],
            vec![handles()],
        ]
        .concat();
        let came = since(&phone, planned);
        assert_eq!(came[..order.len()], order, "{came:#?}");
        // The folder may be listed again after the run.
        assert!(came[order.len()..].iter().all(|call| *call == handles()), "{came:#?}");
        app.end(&phone);
    }

    #[test]
    fn a_move_between_two_phones_deletes_after_the_other_read_its_size() {
        for renames in [true, false] {
            let (from, to) = (first(&[Node::File("a.txt", 3)]), second(renames, &[]));
            let bytes = content(&from, "a.txt");
            let mut app = between(&from, &to);
            to.without_events();
            let question = asked(&mut app, RIGHT, "a.txt");
            let planned = file_calls(&to).len();
            let seen: Arc<Mutex<Vec<Call>>> = Arc::default();
            let (other, whole, calls) = (to.clone(), bytes.clone(), Arc::clone(&seen));
            from.when(Op::DeleteObject, 1, move |_| {
                assert_eq!((content(&other, "a.txt"), names(&other)), (whole, vec!["a.txt".to_owned()]));
                *calls.lock().unwrap() = since(&other, planned);
            });
            app.answer(&question);

            let report = done(app.until_finished());

            assert_eq!((report.items_done, report.lines), (1, Vec::new()));
            assert_eq!((names(&from), content(&to, "a.txt")), (Vec::new(), bytes));
            let new = handle_of(&to, "a.txt");
            let in_its_place = || vec![handles(), info(new), info(new), block(new, 0, 3)];
            let send = vec![(Op::SendObjectInfo, vec![STORAGE, u32::MAX]), (Op::SendObject, Vec::new()), info(new)];
            // Still itself, the name free, renamed and seen so.
            let renaming = [handles(), info(new), handles(), info(new), handles()];
            let renamed = [(Op::SetPropertyValue, vec![new, 0xDC07]), info(new)];
            let named = if renames { [&renaming[..], &renamed[..]].concat() } else { Vec::new() };
            let order = [
                // The name is free, for the look and for the send; where it cannot rename it is looked at once more.
                vec![handles(); if renames { 2 } else { 3 }],
                // The size is read back.
                send,
                named,
                in_its_place(),
                // It is remembered; m3.
                vec![handles(), info(new)],
                in_its_place(),
            ]
            .concat();
            assert_eq!(*seen.lock().unwrap(), order, "{renames}");
            app.end_all(&[&from, &to]);
        }
    }

    /// Answers each question until the operation is over: a conflict and the delete of the old one with Replace, an
    /// error with `to_an_error` the first time and Skip then.
    #[track_caller]
    pub(super) fn until_over(app: &mut App, mut to_an_error: AnswerKey) -> OperationOutcome {
        loop {
            match app.next() {
                Event::QuestionAsked { question } => {
                    let key = question.title.key().as_str();
                    let answer =
                        if [QUESTION_CONFLICT_TITLE, QUESTION_DELETE_FIRST_TITLE].iter().any(|k| k.as_str() == key) {
                            AnswerKey::Replace
                        } else {
                            assert_eq!(key, QUESTION_ERROR_TITLE.as_str());
                            std::mem::replace(&mut to_an_error, AnswerKey::Skip)
                        };
                    app.engine().answer_question(question.id, answer, false, Vec::new()).unwrap();
                }
                Event::OperationFinished { outcome, .. } => return outcome,
                _ => {}
            }
        }
    }

    /// From where and to where `a.txt` is moved.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Way {
        ToTheMac,
        FromTheMac { renames: bool },
        Between { renames: bool },
    }

    /// One move of `a.txt`, its question asked and not answered yet. The phones' own events never come, so that a run
    /// asks the same each time.
    struct Moving {
        way: Way,
        app: App,
        from: Option<FakePhone>,
        to: Option<FakePhone>,
        question: Box<commander_core::QuestionView>,
        source: Vec<u8>,
        /// The bytes of the file that is replaced.
        old: Option<Vec<u8>>,
    }

    /// Which of the two phones.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Side {
        From,
        To,
    }

    impl Moving {
        #[track_caller]
        fn new(way: Way, over: bool) -> Self {
            let old = [Node::File("a.txt", 5)];
            let there = if over { &old[..] } else { &[] };
            let to_phone = |renames| second(renames, there);
            let from_phone = || first(&[Node::File("z.txt", 9), Node::File("a.txt", SIZE)]);
            let (mut app, from, to) = match way {
                Way::ToTheMac => {
                    let from = from_phone();
                    let home = if over { &[("a.txt", 5)][..] } else { &[] };
                    (beside_the_mac(&from, FIRST_ZONE, home), Some(from), None)
                }
                Way::FromTheMac { renames } => {
                    let to = to_phone(renames);
                    (beside_the_mac(&to, ZONE, &[("a.txt", SIZE)]), None, Some(to))
                }
                Way::Between { renames } => {
                    let (from, to) = (from_phone(), to_phone(renames));
                    (between(&from, &to), Some(from), Some(to))
                }
            };
            let panel = if matches!(way, Way::FromTheMac { .. }) { LEFT } else { RIGHT };
            let question = asked(&mut app, panel, "a.txt");
            for phone in from.iter().chain(&to) {
                phone.without_events();
            }
            let home = at_home(&app, "a.txt");
            let source = from.as_ref().map_or_else(|| home.clone(), |from| content(from, "a.txt")).unwrap();
            let old = to.as_ref().map_or_else(|| home.clone(), |to| content(to, "a.txt")).filter(|_| over);
            Self { way, app, from, to, question, source, old }
        }

        fn phone(&self, side: Side) -> Option<&FakePhone> {
            match side {
                Side::From => self.from.as_ref(),
                Side::To => self.to.as_ref(),
            }
        }

        #[track_caller]
        fn run(&mut self, to_an_error: AnswerKey) -> OperationReport {
            self.app.answer(&self.question);
            let outcome = until_over(&mut self.app, to_an_error);
            let is_done = matches!(outcome, OperationOutcome::Done { .. });
            let report = report_of(outcome);
            // A run that failed says why; one that is done says it of the item.
            assert!(!is_done || report.items_done == 1 || !report.lines.is_empty(), "not moved, and in silence");
            report
        }

        /// Where a file of `bytes` is, hidden ones too: the side and the name.
        fn places_of(&self, bytes: &[u8]) -> Vec<(&'static str, String)> {
            let mut places = Vec::new();
            for (side, phone) in [("from", &self.from), ("to", &self.to)] {
                let Some(phone) = phone else { continue };
                let whole = |name: &String| content(phone, name).as_deref() == Some(bytes);
                places.extend(names(phone).into_iter().filter(whole).map(|name| (side, name)));
            }
            let is_the_source = matches!(self.way, Way::FromTheMac { .. });
            for name in self.app.names_at_home() {
                if at_home(&self.app, &name).as_deref() == Some(bytes) {
                    places.push((if is_the_source { "from" } else { "to" }, name));
                }
            }
            places
        }

        /// Each file of the side that the item goes to.
        fn files_at_the_target(&self) -> Vec<(String, Vec<u8>)> {
            let with = |names: Vec<String>, read: &dyn Fn(&str) -> Option<Vec<u8>>| {
                names.into_iter().filter_map(|name| read(&name).map(|bytes| (name, bytes))).collect()
            };
            match &self.to {
                Some(to) => with(names(to), &|name| content(to, name)),
                None => with(self.app.names_at_home(), &|name| at_home(&self.app, name)),
            }
        }

        /// The file is whole on one of the two sides under a name the panel or the report shows, the one it replaces is
        /// too until it is replaced or said to be deleted, and the item is counted only when it was moved.
        #[track_caller]
        fn nothing_is_lost(&self, report: &OperationReport, what: &str) {
            let said = format!("{report:?}");
            let is_shown = |(_, name): &(&str, String)| !name.starts_with('.') || said.contains(name.as_str());
            let has_line = |key: CoreKey| report.lines.iter().any(|line| line.text.key().as_str() == key.as_str());
            // What has the content of no whole file is a part, and somebody has to be told where it is.
            for (name, there) in self.files_at_the_target() {
                let is_whole = there == self.source || self.old.as_ref() == Some(&there);
                assert!(is_whole || said.contains(&name), "{what}: a part at {name}, and nobody said it; {said}");
            }
            let places = self.places_of(&self.source);
            assert!(places.iter().any(is_shown), "{what}: the file is at {places:?}; {said}");
            let target = ("to", "a.txt".to_owned());
            let source = ("from", "a.txt".to_owned());
            let is_moved = places.contains(&target) && !places.contains(&source);
            if report.items_done == 1 {
                assert!(is_moved, "{what}: counted, and the file is at {places:?}; {said}");
            } else if !places.contains(&source) {
                assert!(is_moved && has_line(REPORT_UNKNOWN), "{what}: gone, and not said: {places:?}; {said}");
            }
            let Some(old) = &self.old else { return };
            let is_old_there = self.places_of(old).iter().any(is_shown);
            let is_told = has_line(REPORT_DELETED_FIRST) || has_line(REPORT_DELETED_FIRST_UNKNOWN);
            assert!(
                is_old_there || places.contains(&target) || is_told || has_line(REPORT_UNKNOWN),
                "{what}: the old one is nowhere, the new one at {places:?}; {said}"
            );
        }

        #[track_caller]
        fn end(self) {
            let phones: Vec<&FakePhone> = self.from.iter().chain(&self.to).collect();
            self.app.end_all(&phones);
        }
    }

    /// How often each operation came to the phones in one whole move, from the answer on. The questions about the
    /// storages are counted only up to the first change of the phone: from then on the thread of the phones asks them
    /// too, at any time.
    #[track_caller]
    fn counted(way: Way, over: bool) -> Vec<(Side, Op, usize)> {
        let mut moving = Moving::new(way, over);
        let planned = [Side::From, Side::To].map(|side| moving.phone(side).map_or(0, |phone| phone.calls().len()));
        let report = moving.run(AnswerKey::Skip);
        assert_eq!((report.items_done, &report.lines), (1, &Vec::new()), "{way:?} {over}");
        moving.nothing_is_lost(&report, "whole");
        let mut rows = Vec::new();
        for (side, planned) in [Side::From, Side::To].into_iter().zip(planned) {
            let Some(phone) = moving.phone(side) else { continue };
            let mut calls: Vec<Op> = phone.calls().split_off(planned).iter().map(|call| call.operation).collect();
            // The last that the run asks: of the source whether it is listed on after its delete, of the copy its bytes.
            // What comes after it is of the panels.
            let (last, after) = if side == Side::From { (Op::DeleteObject, 1) } else { (Op::GetPartialObject64, 0) };
            let at = calls.iter().rposition(|call| *call == last).unwrap();
            let of_storages = |call: &Op| matches!(call, Op::GetStorageIds | Op::GetStorageInfo);
            let end = if after == 0 {
                at
            } else {
                at + calls[at..].iter().position(|call| *call == Op::GetObjectHandles).unwrap()
            };
            calls.truncate(end + 1);
            let acts = [Op::SendObjectInfo, Op::DeleteObject, Op::SetPropertyValue];
            let begun = calls.iter().position(|call| acts.contains(call)).unwrap_or(calls.len());
            let mut counts: BTreeMap<Op, usize> = BTreeMap::new();
            for (_, call) in calls.into_iter().enumerate().filter(|(at, call)| *at < begun || !of_storages(call)) {
                *counts.entry(call).or_default() += 1;
            }
            rows.extend(counts.into_iter().map(|(operation, count)| (side, operation, count)));
        }
        moving.end();
        rows
    }

    /// What goes wrong at one request of `operation`.
    pub(super) fn faults(operation: Op) -> Vec<Fault> {
        let unplug = |bytes| Fault::UnplugAfter { operation, bytes };
        let refuse = |code| Fault::Refuse { operation, code };
        // A general error; of an act also the words that may mean "in part".
        let mut faults = vec![unplug(0), Fault::Silent { operation }, refuse(0x2002)];
        if matches!(operation, Op::SendObject | Op::SendPartialObject | Op::GetPartialObject64) {
            faults.push(unplug(1000));
        }
        if operation == Op::DeleteObject {
            faults.push(refuse(0x2012));
        }
        faults
    }

    /// The table of every request: one whole move is counted, then it is made once for each of its requests and each
    /// fault, on fresh phones.
    #[track_caller]
    fn at_every_request(way: Way, over: bool) {
        let rows = counted(way, over);
        for (side, operation, count) in &rows {
            for nth in 1..=*count {
                for fault in faults(*operation) {
                    let answers: &[AnswerKey] = match fault {
                        Fault::Refuse { .. } => &[AnswerKey::Skip, AnswerKey::Retry],
                        _ => &[AnswerKey::Skip],
                    };
                    for answer in answers {
                        let what = format!("{way:?}, over {over}: {side:?} {operation:?} {nth} {fault:?} {answer:?}");
                        let mut moving = Moving::new(way, over);
                        moving.phone(*side).unwrap().fail_at(nth, fault.clone());
                        let report = moving.run(*answer);
                        moving.nothing_is_lost(&report, &what);
                        let waiting = moving.phone(*side).unwrap().unused_cues();
                        assert!(waiting.is_empty(), "{what}: {waiting:?}");
                        moving.end();
                    }
                }
            }
        }
        let has = |operation| rows.iter().any(|(_, of, _)| *of == operation);
        assert!(way == Way::ToTheMac || has(Op::SendObject), "{rows:?}");
        assert!(matches!(way, Way::FromTheMac { .. }) || has(Op::DeleteObject), "{rows:?}");
    }

    #[test]
    fn an_unplug_of_either_phone_never_loses_the_file() {
        at_every_request(Way::Between { renames: true }, false);
    }

    #[test]
    fn an_unplug_of_either_phone_never_loses_the_file_where_it_cannot_rename() {
        at_every_request(Way::Between { renames: false }, false);
    }

    #[test]
    fn an_unplug_in_a_replacement_between_two_phones_never_loses_the_file() {
        at_every_request(Way::Between { renames: true }, true);
    }

    #[test]
    fn an_unplug_after_the_old_one_was_deleted_first_never_loses_the_file() {
        at_every_request(Way::Between { renames: false }, true);
    }

    #[test]
    fn an_unplug_in_a_move_to_the_mac_never_loses_the_file() {
        at_every_request(Way::ToTheMac, false);
        at_every_request(Way::ToTheMac, true);
    }

    #[test]
    fn an_unplug_in_a_move_from_the_mac_never_loses_the_file() {
        for renames in [true, false] {
            at_every_request(Way::FromTheMac { renames }, false);
        }
    }

    #[test]
    fn an_unplug_in_a_replacement_from_the_mac_never_loses_the_file() {
        for renames in [true, false] {
            at_every_request(Way::FromTheMac { renames }, true);
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn two_equal_names_are_both_moved_to_the_mac() {
        let phone = first(&[Node::File("a.jpg", 3)]).with_twin("Internal/a.jpg");
        let bytes = content(&phone, "a.jpg").unwrap();
        let mut app = beside_the_mac(&phone, FIRST_ZONE, &[]);
        app.engine().select(RIGHT, SelectRequest::All).unwrap();
        app.run(RIGHT, "move");
        app.confirm();

        let report = done(app.until_finished());

        assert_eq!((report.items_done, report.lines), (2, Vec::new()));
        assert_eq!(names(&phone), Vec::<String>::new());
        assert_eq!(at_home(&app, "a.jpg"), Some(bytes.clone()));
        // The twin of the fake is 7 bytes long.
        let twin = at_home(&app, "a (2).jpg").unwrap();
        assert_eq!(twin.len(), 7);
        assert_ne!(twin[..3], bytes[..]);
        app.end(&phone);
    }

    #[test]
    fn a_folder_goes_from_the_mac_to_a_phone_and_back() {
        for renames in [true, false] {
            let phone = second(renames, &[]);
            let mut app = beside_the_mac(&phone, ZONE, &[("trip/a.jpg", 3), ("trip/in/b.jpg", SIZE)]);
            let bytes = ["a.jpg", "in/b.jpg"].map(|name| at_home(&app, &format!("trip/{name}")));

            let report = done(moved(&mut app, LEFT, "trip"));

            assert_eq!((report.items_done, report.lines), (1, Vec::new()), "{renames}");
            assert!(!app.home.join("trip").exists());
            assert_eq!(["a.jpg", "in/b.jpg"].map(|name| content(&phone, &format!("trip/{name}"))), bytes);

            app.until_panel(RIGHT, |view| view.rows.entries.iter().any(|entry| entry.name == "trip"));
            let report = done(moved(&mut app, RIGHT, "trip"));

            assert_eq!((report.items_done, report.lines), (1, Vec::new()), "{renames}");
            assert_eq!(names(&phone), Vec::<String>::new());
            assert_eq!(["a.jpg", "in/b.jpg"].map(|name| at_home(&app, &format!("trip/{name}"))), bytes);
            app.end(&phone);
        }
    }
}
