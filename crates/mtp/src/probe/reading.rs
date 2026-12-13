//! The reading probe: what a phone answers when it is only read.

use std::time::Duration;

use commander_core::{UsbError, UsbEvents, UsbLink};

use super::Asked;
use super::listing::listing;
use super::report::{Report, Value};
use super::speed::{speeds, stopped_read};
use super::turn::Turn;
use super::watched::{Notes, Watched};
use crate::codec::Decoder;
use crate::codes::{Op, STORAGE_ADDED};
use crate::container::{Container, ContainerKind};
use crate::datasets::{Access, DeviceInfo, StorageInfo};
use crate::error::MtpError;
use crate::session::questions::DATASET;
use crate::session::{self, Flow, Session};

/// The only operations the reading probe may send.
pub(crate) const READS: [Op; 12] = [
    Op::GetDeviceInfo,
    Op::OpenSession,
    Op::CloseSession,
    Op::GetStorageIds,
    Op::GetStorageInfo,
    Op::GetObjectHandles,
    Op::GetObjectInfo,
    Op::GetObject,
    Op::GetObjectPropsSupported,
    Op::GetObjectPropValue,
    Op::GetObjectPropList,
    Op::GetPartialObject64,
];

/// The longest a whole run may take, its closing left out.
const RUN: Duration = Duration::from_secs(600);
/// How long the person has to unlock the phone or to choose "File transfer".
const HANDS: Duration = Duration::from_secs(60);
/// How long after a storage came the wait goes on, for the events that follow.
const AFTERWARDS: Duration = Duration::from_secs(5);
/// One wait for an event.
const EVENT: Duration = Duration::from_secs(1);
/// The most events said one by one.
const EVENTS_SAID: u64 = 20;
/// The wait for an answer to a command whose send failed.
const ANYWAY: Duration = Duration::from_secs(5);
/// The limit of the status request asked for itself.
const STATUS: Duration = Duration::from_secs(1);

/// A `Turn` that refuses any other operation before a byte is sent, and any at all once its time is over.
///
/// Past `end` a question is `Cancelled` unsent, and a read under way is stopped. The closing is always sent.
pub(crate) struct Reading<'a> {
    turn: Turn<'a>,
    clock: &'a dyn Fn() -> Duration,
    end: Duration,
}

impl<'a> Reading<'a> {
    pub(crate) fn new(turn: Turn<'a>, clock: &'a dyn Fn() -> Duration, end: Duration) -> Self {
        Self { turn, clock, end }
    }

    pub(super) fn is_over(&self) -> bool {
        (self.clock)() >= self.end
    }

    /// The turn for an operation that changes. Called by the writing probe's `FencedTurn` alone, each time after its
    /// fence; a development build has no such way out.
    #[cfg(not(debug_assertions))]
    pub(super) fn changing(&mut self) -> Result<&mut Turn<'a>, MtpError> {
        if self.is_over() { Err(MtpError::Cancelled) } else { Ok(&mut self.turn) }
    }

    #[cfg(not(debug_assertions))]
    pub(super) fn end(&self) -> Duration {
        self.end
    }

    /// Another end: what was made is deleted in a time of its own.
    #[cfg(not(debug_assertions))]
    pub(super) fn set_end(&mut self, end: Duration) {
        self.end = end;
    }

    /// Stopped by us, not refused by the phone: it was never asked.
    fn may_ask(&self, op: Op) -> Result<(), MtpError> {
        if READS.contains(&op) && !self.is_over() { Ok(()) } else { Err(MtpError::Cancelled) }
    }

    /// `work` with at most `time` of what is left; `None` when that time, and not the whole run's, ended it.
    pub(crate) fn within<T>(
        &mut self,
        time: Duration,
        work: impl FnOnce(&mut Self) -> Result<T, MtpError>,
    ) -> Result<Option<T>, MtpError> {
        let whole = self.end;
        self.end = whole.min((self.clock)().saturating_add(time));
        let done = work(self);
        let over = self.is_over();
        self.end = whole;
        match done {
            Err(MtpError::Cancelled) if over && !self.is_over() => Ok(None),
            done => done.map(Some),
        }
    }

    pub(crate) fn open(&mut self) -> Result<(), MtpError> {
        self.turn.open()
    }

    pub(crate) fn close(&mut self) -> Result<(), MtpError> {
        self.turn.close()
    }

    pub(crate) fn ask(&mut self, op: Op, params: &[u32]) -> Result<[u32; 5], MtpError> {
        self.may_ask(op)?;
        self.turn.ask(op, params)
    }

    pub(crate) fn read(
        &mut self,
        op: Op,
        params: &[u32],
        data: &mut dyn FnMut(&[u8]) -> Flow,
    ) -> Result<[u32; 5], MtpError> {
        self.may_ask(op)?;
        let (clock, end) = (self.clock, self.end);
        self.turn.read(op, params, &mut |block| if clock() >= end { Flow::Break(()) } else { data(block) })
    }

    pub(crate) fn read_all(&mut self, op: Op, params: &[u32], most: usize) -> Result<Vec<u8>, MtpError> {
        gathered(most, |data| self.read(op, params, data))
    }

    /// Brings the phone back after an error that may have left it in the middle of a transaction; whether it is there.
    pub(super) fn recover_from(&mut self, error: MtpError, report: &mut Report) -> bool {
        match error {
            MtpError::Link(UsbError::Gone) => false,
            MtpError::Refused { .. } | MtpError::Cancelled | MtpError::SourceEnded => true,
            MtpError::Malformed | MtpError::Link(_) => {
                let back = self.turn.recover().is_ok();
                report.say("back after the error", &[Value::Yes(back)]);
                back
            }
        }
    }
}

/// The bytes `read` hands on; more than `most` stops it and is `Malformed`.
fn gathered(
    most: usize,
    read: impl FnOnce(&mut dyn FnMut(&[u8]) -> Flow) -> Result<[u32; 5], MtpError>,
) -> Result<Vec<u8>, MtpError> {
    let mut all = Vec::new();
    let mut too_many = false;
    let read = read(&mut |block| {
        too_many = block.len() > most - all.len();
        if too_many {
            return Flow::Break(());
        }
        all.extend_from_slice(block);
        Flow::Continue(())
    });
    match read {
        Err(MtpError::Cancelled) if too_many => Err(MtpError::Malformed),
        read => read.map(|_| all),
    }
}

/// The run's clock and its output.
pub(crate) struct Desk<'a> {
    pub(crate) clock: &'a dyn Fn() -> Duration,
    pub(crate) report: &'a mut Report,
}

impl Desk<'_> {
    /// `work` and how long it took.
    pub(crate) fn timed<T>(&self, work: impl FnOnce() -> T) -> (T, Duration) {
        let start = (self.clock)();
        let done = work();
        (done, (self.clock)().saturating_sub(start))
    }
}

/// A refusal is an answer to measure: it is said and the run goes on. Any other error ends it.
pub(crate) fn unless_refused<T>(
    asked: Result<T, MtpError>,
    label: &'static str,
    report: &mut Report,
) -> Result<Option<T>, MtpError> {
    match asked {
        Ok(answer) => Ok(Some(answer)),
        Err(error @ MtpError::Refused { .. }) => {
            report.say(label, &[Value::Word("refused"), Value::error(error)]);
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

/// Measures and says, in the order of the plan's step; the session is closed however the run ends.
pub(crate) fn read_the_phone(
    link: Box<dyn UsbLink>,
    events: &mut dyn UsbEvents,
    asked: &Asked,
    clock: &dyn Fn() -> Duration,
    report: &mut Report,
) -> Result<(), MtpError> {
    let notes = Notes::default();
    let mut watched = Watched::new(link, &notes);
    let end = clock().saturating_add(RUN);
    let mut desk = Desk { clock, report };
    desk.report.say("packet, bytes", &[Value::count(watched.packet())]);
    let read = Session::alone(Box::new(watched.clone()), |turn| {
        let device = device(turn, &mut watched, &notes, end, &mut desk)?;
        let mut reading = Reading::new(Turn::new(turn), clock, end);
        let (opened, took) = desk.timed(|| reading.open());
        let read = opened.and_then(|()| {
            desk.report.say("session opened", &[Value::time(took)]);
            in_a_session(&mut reading, events, asked, &device, &notes, &mut desk)
        });
        // After a failed opening too: the phone may have opened the session without our hearing of it.
        let closed = end_session(&mut reading, read.err(), &mut desk);
        read.and(closed)
    });
    match read {
        Ok(()) => {}
        Err(MtpError::Cancelled) if clock() >= end => {
            desk.report.say("the run's ten minutes are over: it was stopped", &[]);
        }
        Err(error) => desk.report.say("the run ended early", &[Value::error(error)]),
    }
    let gone = read == Err(MtpError::Link(UsbError::Gone));
    if !gone {
        // Asked when nothing is under way, so one that never comes back costs no other measurement.
        let (status, took) = desk.timed(|| watched.status(STATUS));
        let said = status.map_or_else(|error| Value::error(error.into()), Value::Code);
        desk.report.say("a status request, nothing under way", &[said, Value::time(took)]);
    }
    let seen = notes.seen();
    desk.report.say("sends, and those not taken whole", &[Value::count(seen.sends), Value::count(seen.failed_sends)]);
    if gone {
        desk.report.say("the phone left, perhaps to plug in anew: run the probe again", &[]);
    }
    read
}

/// Closes the session, after a recovery where `error` needs one; whatever that gives, the closing is tried: a session
/// left open is in the way of the next program.
pub(super) fn end_session(
    reading: &mut Reading<'_>,
    error: Option<MtpError>,
    desk: &mut Desk<'_>,
) -> Result<(), MtpError> {
    if let Some(error) = error {
        if error == MtpError::Link(UsbError::Gone) {
            return Ok(());
        }
        reading.recover_from(error, desk.report);
    }
    let (closed, took) = desk.timed(|| reading.close());
    desk.report.say("session closed", &[Value::Yes(closed.is_ok()), Value::time(took)]);
    closed
}

/// Opens one session more, on a link claimed anew, and closes it; `before` is what the run before ended with.
pub(crate) fn next_session(
    link: Box<dyn UsbLink>,
    before: Result<(), MtpError>,
    clock: &dyn Fn() -> Duration,
    report: &mut Report,
) {
    // What went wrong in it is said by it.
    let _ = Session::alone(link, |turn| {
        let mut reading = Reading::new(Turn::new(turn), clock, Duration::MAX);
        if before.is_err() && !in_step(&mut reading, report) {
            report.say("the phone answers no closing by its number: no next session was tried", &[]);
        } else {
            open_and_close(&mut reading, report);
        }
        Ok(())
    });
}

fn open_and_close(reading: &mut Reading<'_>, report: &mut Report) {
    let opened = reading.open();
    report.say("the next session opens", &[opened.map_or_else(Value::error, |()| Value::Yes(true))]);
    if let Err(error) = opened {
        reading.recover_from(error, report);
    }
    report.say("the next session closes", &[Value::Yes(reading.close().is_ok())]);
}

/// Whether the phone answers a closing by its own number. Every opening has the number 0, so an answer that comes late
/// would pass for the next one's; the phone answers in order, so after this none is left.
fn in_step(reading: &mut Reading<'_>, report: &mut Report) -> bool {
    for _ in 0..2 {
        match reading.close() {
            // Refused when no session was open: an answer all the same.
            Ok(()) | Err(MtpError::Refused { .. }) => return true,
            Err(error) => {
                reading.recover_from(error, report);
            }
        }
    }
    false
}

fn device(
    turn: &mut session::Turn<'_>,
    watched: &mut Watched,
    notes: &Notes,
    end: Duration,
    desk: &mut Desk<'_>,
) -> Result<DeviceInfo, MtpError> {
    let mut reading = Reading::new(Turn::new(turn), desk.clock, end);
    let (read, took) = desk.timed(|| reading.read_all(Op::GetDeviceInfo, &[], DATASET));
    if let Err(error) = read {
        if notes.seen().failed_sends == 0 {
            reading.recover_from(error, desk.report);
        } else {
            // An answer to a send called failed means that the send's reported length is wrong, not the send.
            let mut packet = vec![0; watched.packet()];
            let came = watched.receive(&mut packet, ANYWAY);
            desk.report.say("the first send failed; an answer came anyway", &[Value::Yes(came.is_ok())]);
            // A receive still under way has a length the recovery does not know; a failure shows in the recovery.
            let _ = watched.clear_halts();
            reading.recover_from(error, desk.report);
        }
    }
    let bytes = read?;
    let device = DeviceInfo::read(&bytes)?;
    desk.report.say("device info", &[Value::count(bytes.len()), Value::time(took)]);
    let alone = notes.seen().first_transfer == Some(crate::container::HEADER);
    desk.report.say("the first packet was the header alone", &[Value::Yes(alone)]);
    for op in Op::ALL {
        desk.report.say("offers", &[Value::Word(name_of(op)), Value::Yes(device.operations.contains(&op.code()))]);
    }
    let others = device.operations.iter().filter(|code| Op::ALL.iter().all(|op| op.code() != **code)).count();
    desk.report.say("other operations offered", &[Value::count(others)]);
    desk.report.device_info(&bytes);
    Ok(device)
}

fn in_a_session(
    reading: &mut Reading<'_>,
    events: &mut dyn UsbEvents,
    asked: &Asked,
    device: &DeviceInfo,
    notes: &Notes,
    desk: &mut Desk<'_>,
) -> Result<(), MtpError> {
    let mut shown = storages(reading, "storages", desk)?;
    if shown.is_empty() {
        wait_for_a_storage(events, desk)?;
        shown = storages(reading, "storages after the wait", desk)?;
    }
    let Some(&storage) = shown.first() else { return Ok(()) };
    if !asked.moment.is_whole() {
        return Ok(());
    }
    let Some(files) = listing(reading, storage, asked.folder.as_deref(), device, desk)? else { return Ok(()) };
    speeds(reading, &files, device, desk)?;
    stopped_read(reading, &files, notes, desk)
}

/// The storages there are, each said; a slot without a card (its low 16 bits are 0) is said and left out.
pub(super) fn storages(
    reading: &mut Reading<'_>,
    label: &'static str,
    desk: &mut Desk<'_>,
) -> Result<Vec<u32>, MtpError> {
    let bytes = reading.read_all(Op::GetStorageIds, &[], DATASET)?;
    let all = Decoder::new(&bytes).u32s()?;
    let there: Vec<u32> = all.iter().copied().filter(|storage| storage & 0xFFFF != 0).collect();
    desk.report.say(label, &[Value::count(there.len())]);
    if there.len() < all.len() {
        desk.report.say("slots without a card", &[Value::count(all.len() - there.len())]);
    }
    for (index, storage) in there.iter().enumerate() {
        let info = reading.read_all(Op::GetStorageInfo, &[*storage], DATASET);
        let Some(bytes) = unless_refused(info, "storage info", desk.report)? else { continue };
        let info = StorageInfo::read(&bytes)?;
        let access = match info.access {
            Access::ReadWrite => "read and write",
            Access::ReadOnly => "read only",
            Access::ReadOnlyWithDelete => "read and delete only",
        };
        let used = u128::from(info.total.saturating_sub(info.free)) * 100 / u128::from(info.total.max(1));
        let full = Value::Percent(u64::try_from(used).unwrap_or(u64::MAX));
        desk.report.say("storage, its access and how full", &[Value::Word(access), full]);
        if index == 0 {
            desk.report.storage_info(&bytes);
        }
    }
    Ok(there)
}

/// Says what the phone says by itself while the person unlocks it, for at most a minute.
pub(super) fn wait_for_a_storage(events: &mut dyn UsbEvents, desk: &mut Desk<'_>) -> Result<(), MtpError> {
    desk.report.say("NOW: unlock the phone, or choose File transfer, within 60 s", &[]);
    let start = (desk.clock)();
    let mut end = HANDS;
    let mut count = 0;
    loop {
        let now = (desk.clock)().saturating_sub(start);
        if now >= end {
            break;
        }
        let event = match events.next(EVENT) {
            Ok(None) => continue,
            Ok(Some(event)) => event,
            Err(error) => {
                let at = (desk.clock)().saturating_sub(start);
                desk.report.say("the events ended", &[Value::error(error.into()), Value::time(at)]);
                return Err(error.into());
            }
        };
        let at = (desk.clock)().saturating_sub(start);
        let code = Container::read(&event)
            .ok()
            .and_then(|(container, _)| (container.kind == ContainerKind::Event).then_some(container.code));
        count += 1;
        if count <= EVENTS_SAID {
            let said = code.map_or(Value::Word("no event"), Value::Code);
            desk.report.say("event, its time and its bytes", &[said, Value::time(at), Value::count(event.len())]);
        }
        if code == Some(STORAGE_ADDED) {
            end = end.min(at + AFTERWARDS);
        }
    }
    desk.report.say("events in the wait", &[Value::Count(count)]);
    Ok(())
}

fn name_of(op: Op) -> &'static str {
    match op {
        Op::GetDeviceInfo => "GetDeviceInfo",
        Op::OpenSession => "OpenSession",
        Op::CloseSession => "CloseSession",
        Op::GetStorageIds => "GetStorageIds",
        Op::GetStorageInfo => "GetStorageInfo",
        Op::GetObjectHandles => "GetObjectHandles",
        Op::GetObjectInfo => "GetObjectInfo",
        Op::GetObject => "GetObject",
        Op::DeleteObject => "DeleteObject",
        Op::SendObjectInfo => "SendObjectInfo",
        Op::SendObject => "SendObject",
        Op::MoveObject => "MoveObject",
        Op::GetObjectPropsSupported => "GetObjectPropsSupported",
        Op::GetObjectPropValue => "GetObjectPropValue",
        Op::SetObjectPropValue => "SetObjectPropValue",
        Op::GetObjectPropList => "GetObjectPropList",
        Op::GetPartialObject64 => "GetPartialObject64",
        Op::SendPartialObject => "SendPartialObject",
        Op::TruncateObject => "TruncateObject",
        Op::BeginEditObject => "BeginEditObject",
        Op::EndEditObject => "EndEditObject",
    }
}

#[cfg(test)]
mod tests {
    use commander_core::UsbError;

    use super::read_the_phone;
    use crate::error::MtpError;
    use crate::probe::report::Report;
    use crate::probe::scripted_phone::{ScriptedEvents, TestTime};
    use crate::probe::{Asked, Moment};
    use crate::session::scripted_link::{ScriptedLink, lent};

    /// The lines of a run against `link`, the events as given.
    fn run(
        link: &mut ScriptedLink,
        moment: Moment,
        folder: Option<&str>,
        events: Vec<Vec<u8>>,
    ) -> (Result<(), MtpError>, Vec<String>) {
        run_in(&TestTime::default(), link, moment, folder, events.into_iter().map(Ok).collect())
    }

    /// The same, in a time the link can move.
    fn run_in(
        time: &TestTime,
        link: &mut ScriptedLink,
        moment: Moment,
        folder: Option<&str>,
        events: Vec<Result<Vec<u8>, UsbError>>,
    ) -> (Result<(), MtpError>, Vec<String>) {
        let mut events = ScriptedEvents::new(time, events);
        let asked = Asked { moment, folder: folder.map(str::to_owned) };
        let mut report = Report::new(|_| {});
        let read = lent(link, |link| read_the_phone(link, &mut events, &asked, &|| time.now(), &mut report));
        (read, report.lines().to_vec())
    }

    /// The line that starts with `label`.
    fn line<'a>(lines: &'a [String], label: &str) -> &'a str {
        lines.iter().find(|line| line.starts_with(label)).expect(label)
    }

    mod negative {
        use std::collections::BTreeSet;
        use std::ops::ControlFlow;
        use std::time::Duration;

        use commander_core::UsbError;

        use super::{line, run, run_in};
        use crate::codes::{OK, Op, SESSION_ALREADY_OPEN};
        use crate::container::ContainerKind;
        use crate::error::MtpError;
        use crate::probe::Moment;
        use crate::probe::reading::{READS, Reading};
        use crate::probe::scripted_phone::{STORAGE, TestTime, device_info, odd_phone, phone};
        use crate::probe::turn::Turn;
        use crate::session::scripted_link::{ScriptedLink, Transfer, answered, container, lent};
        use crate::session::{self, Session};

        #[test]
        fn an_operation_that_changes_is_refused_and_nothing_is_sent() {
            let mut link = phone(vec![vec![STORAGE]]);
            let changes: Vec<Op> = Op::ALL.into_iter().filter(|op| !READS.contains(op)).collect();
            assert_eq!(changes.len(), 9);

            let asked = |turn: &mut session::Turn<'_>| {
                let mut reading = Reading::new(Turn::new(turn), &|| Duration::ZERO, Duration::MAX);
                for op in changes {
                    assert_eq!(reading.ask(op, &[4]), Err(MtpError::Cancelled), "{op:?}");
                    assert_eq!(reading.read(op, &[4], &mut |_| ControlFlow::Continue(())), Err(MtpError::Cancelled));
                    assert_eq!(reading.read_all(op, &[4], 10), Err(MtpError::Cancelled), "{op:?}");
                }
                Ok(())
            };
            lent(&mut link, |link| Session::alone(link, asked)).unwrap();
            assert_eq!(link.sent, [] as [Vec<u8>; 0]);
        }

        #[test]
        fn the_whole_run_sends_only_reading_operations() {
            let mut link = phone(vec![vec![STORAGE]]);
            run(&mut link, Moment::Unlocked, None, Vec::new()).0.unwrap();

            let commands = link.commands();
            assert_eq!(commands.len(), link.sent.len());
            let sent: BTreeSet<u16> = commands.into_iter().map(|(op, _, _)| op).collect();
            // The size of a file over 4 GiB alone needs the property's value, and this phone has none.
            let expected: BTreeSet<u16> =
                READS.into_iter().filter(|op| *op != Op::GetObjectPropValue).map(Op::code).collect();
            assert_eq!(sent, expected);
        }

        #[test]
        fn the_output_holds_no_text_of_the_phone() {
            // "CANARY" in UTF-16, as hex.
            let canary = "430041004E00410052005900";
            for folder in [None, Some("CANARY-photos/CANARY-camera"), Some("CANARY-nowhere")] {
                for storages in [vec![vec![STORAGE]], vec![vec![], vec![STORAGE]]] {
                    let (read, lines) = run(&mut phone(storages), Moment::Unlocked, folder, Vec::new());

                    let all = lines.concat();
                    assert_eq!(read, Ok(()));
                    assert!(!all.contains("CANARY"), "{lines:#?}");
                    assert!(!all.replace(' ', "").contains(canary), "{lines:#?}");
                }
            }
        }

        #[test]
        fn a_phone_without_storages_is_not_listed() {
            let mut link = phone(vec![vec![]]);
            let (read, lines) = run(&mut link, Moment::Unlocked, None, Vec::new());

            assert_eq!(read, Ok(()));
            assert_eq!(line(&lines, "storages after the wait"), "storages after the wait: 0");
            assert_eq!(line(&lines, "events in the wait"), "events in the wait: 0");
            assert!(link.commands().iter().all(|(op, _, _)| *op != Op::GetObjectHandles.code()));
            assert!(line(&lines, "session closed").starts_with("session closed: yes"));
        }

        #[test]
        fn a_run_that_fails_closes_the_session() {
            // The storages never come: the phone falls silent.
            let mut link = ScriptedLink::answering(512, |op, transaction, _| {
                if op == Op::GetStorageIds.code() {
                    return Vec::new();
                }
                let mut transfers = Vec::new();
                if op == Op::GetDeviceInfo.code() {
                    transfers.push(Transfer::Bytes(container(ContainerKind::Data, op, transaction, &device_info())));
                }
                transfers.push(answered(OK, transaction, &[]));
                transfers
            });
            let (read, lines) = run(&mut link, Moment::Unlocked, None, Vec::new());

            assert_eq!(read, Err(MtpError::Link(UsbError::TimedOut)));
            assert_eq!(line(&lines, "the run ended early"), "the run ended early: timed out");
            assert!(line(&lines, "session closed").starts_with("session closed: yes"));
            assert_eq!(link.commands().last().unwrap().0, Op::CloseSession.code());
        }

        #[test]
        fn an_opening_without_an_answer_is_recovered_and_closed() {
            let silent = |op: u16, _: u32, _: &[u32]| (op == Op::OpenSession.code()).then(Vec::new);
            let mut link = odd_phone(vec![vec![STORAGE]], Box::new(silent));
            let (read, lines) = run(&mut link, Moment::Locked, None, Vec::new());

            assert_eq!(read, Err(MtpError::Link(UsbError::TimedOut)));
            assert_eq!(link.cancelled, [0]);
            assert_eq!(link.commands().last().unwrap().0, Op::CloseSession.code());
            assert!(line(&lines, "session closed").starts_with("session closed: yes"));
        }

        #[test]
        fn a_second_try_of_the_opening_is_recovered_by_its_own_number() {
            let mut tried = false;
            let silent = move |op: u16, transaction: u32, _: &[u32]| {
                (op == Op::OpenSession.code()).then(|| {
                    let again = std::mem::replace(&mut tried, true);
                    if again { Vec::new() } else { vec![answered(SESSION_ALREADY_OPEN, transaction, &[])] }
                })
            };
            let mut link = odd_phone(vec![vec![STORAGE]], Box::new(silent));
            run(&mut link, Moment::Locked, None, Vec::new()).0.unwrap_err();

            assert_eq!(link.cancelled, [0]);
        }

        #[test]
        fn a_device_info_cut_short_is_recovered() {
            let cut = |op: u16, transaction: u32, _: &[u32]| {
                (op == Op::GetDeviceInfo.code()).then(|| {
                    let mut bytes = container(ContainerKind::Data, op, transaction, &device_info());
                    bytes.truncate(40);
                    vec![Transfer::Bytes(bytes)]
                })
            };
            let mut link = odd_phone(vec![vec![STORAGE]], Box::new(cut));
            let (read, lines) = run(&mut link, Moment::Locked, None, Vec::new());

            assert_eq!(read, Err(MtpError::Malformed));
            assert_eq!((link.cancelled, link.halts_cleared), (vec![0], 1));
            assert_eq!(line(&lines, "back after the error"), "back after the error: yes");
        }

        #[test]
        fn more_bytes_than_asked_stop_the_read() {
            // 2 MiB more than asked, then as if without end: only what is asked may be read of it.
            let more = |op: u16, transaction: u32, params: &[u32]| {
                (op == Op::GetPartialObject64.code()).then(|| {
                    let length = usize::try_from(params[3]).unwrap() + 2 * 1024 * 1024;
                    vec![Transfer::Bytes(container(ContainerKind::Data, op, transaction, &vec![7; length]))]
                })
            };
            let mut link = odd_phone(vec![vec![STORAGE]], Box::new(more));
            let (read, lines) = run(&mut link, Moment::Unlocked, None, Vec::new());

            assert_eq!(read, Ok(()));
            assert_eq!(lines.iter().filter(|line| *line == "read in blocks: more came than asked, stopped").count(), 2);
            // One question for each of the two blocks, and the stop of measurement 9.
            assert_eq!(link.cancelled.len(), 3);
        }

        #[test]
        fn a_file_longer_than_it_said_stops_the_read() {
            let more = |op: u16, transaction: u32, params: &[u32]| {
                (op == Op::GetObject.code() && params != [4])
                    .then(|| vec![Transfer::Bytes(container(ContainerKind::Data, op, transaction, &[7; 5000]))])
            };
            let mut link = odd_phone(vec![vec![STORAGE]], Box::new(more));
            let (read, lines) = run(&mut link, Moment::Unlocked, None, Vec::new());

            assert_eq!(read, Ok(()));
            assert_eq!(line(&lines, "the smallest files"), "the smallest files whole: more came than said, stopped");
        }

        #[test]
        fn a_phone_that_sends_a_byte_a_time_is_asked_once_for_each_block() {
            let byte = |op: u16, transaction: u32, _: &[u32]| {
                (op == Op::GetPartialObject64.code()).then(|| {
                    let data = container(ContainerKind::Data, op, transaction, &[7]);
                    vec![Transfer::Bytes(data), answered(OK, transaction, &[1])]
                })
            };
            let mut link = odd_phone(vec![vec![STORAGE]], Box::new(byte));
            let (read, _) = run(&mut link, Moment::Unlocked, None, Vec::new());

            assert_eq!(read, Ok(()));
            let asked = |(op, _, _): &&(u16, u32, Vec<u32>)| *op == Op::GetPartialObject64.code();
            assert_eq!(link.commands().iter().filter(asked).count(), 2);
        }

        #[test]
        fn a_run_past_its_ten_minutes_is_closed_and_said() {
            let time = TestTime::default();
            let slow = time.clone();
            let info = move |op: u16, _: u32, _: &[u32]| {
                if op == Op::GetStorageInfo.code() {
                    slow.pass(Duration::from_secs(601));
                }
                None
            };
            let mut link = odd_phone(vec![vec![STORAGE]], Box::new(info));
            let (read, lines) = run_in(&time, &mut link, Moment::Unlocked, None, Vec::new());

            assert_eq!(read, Err(MtpError::Cancelled));
            assert_eq!(line(&lines, "the run's ten"), "the run's ten minutes are over: it was stopped");
            assert!(line(&lines, "session closed").starts_with("session closed: yes"));
            assert!(link.commands().iter().all(|(op, _, _)| *op != Op::GetObjectHandles.code()));
        }

        #[test]
        fn a_read_past_the_ten_minutes_is_stopped_inside() {
            let time = TestTime::default();
            let slow = time.clone();
            let whole = move |op: u16, _: u32, params: &[u32]| {
                if op == Op::GetObject.code() && params == [4] {
                    slow.pass(Duration::from_secs(601));
                }
                None
            };
            let mut link = odd_phone(vec![vec![STORAGE]], Box::new(whole));
            let (read, lines) = run_in(&time, &mut link, Moment::Unlocked, None, Vec::new());

            assert_eq!(read, Err(MtpError::Cancelled));
            assert_eq!(link.cancelled.len(), 1);
            assert_eq!(lines.iter().filter(|line| line.starts_with("a read stopped")).count(), 0);
            assert!(line(&lines, "session closed").starts_with("session closed: yes"));
        }

        #[test]
        fn a_refused_listing_says_its_code() {
            let mut asked = 0;
            let refused = move |op: u16, transaction: u32, params: &[u32]| {
                // The search asks the folder with the most entries once; the listing is the second question.
                asked += u32::from(op == Op::GetObjectHandles.code() && params[2] == 3);
                (op == Op::GetObjectHandles.code() && asked == 2).then(|| vec![answered(0x200F, transaction, &[])])
            };
            let mut link = odd_phone(vec![vec![STORAGE]], Box::new(refused));
            let (read, lines) = run(&mut link, Moment::Unlocked, None, Vec::new());

            assert_eq!(read, Ok(()));
            assert_eq!(line(&lines, "the folder's entries"), "the folder's entries, by its handles: refused, 0x200f");
        }

        #[test]
        fn a_phone_that_leaves_in_the_wait_is_said_and_nothing_more_is_sent() {
            let mut link = phone(vec![vec![]]);
            let time = TestTime::default();
            let events = vec![Err(UsbError::Gone)];
            let (read, lines) = run_in(&time, &mut link, Moment::Charging, None, events);

            assert_eq!(read, Err(MtpError::Link(UsbError::Gone)));
            assert_eq!(lines.last().unwrap(), "the phone left, perhaps to plug in anew: run the probe again");
            assert_eq!(link.commands().last().unwrap().0, Op::GetStorageIds.code());
            assert_eq!((link.cancelled.len(), link.statuses_asked), (0, 0));
        }

        #[test]
        fn only_the_unlocked_moment_lists_and_reads() {
            for moment in [Moment::FreshPlug, Moment::Locked, Moment::Charging, Moment::CameraOpened] {
                let mut link = phone(vec![vec![STORAGE]]);
                run(&mut link, moment, None, Vec::new()).0.unwrap();

                let asked = |op: Op| link.commands().iter().any(|(sent, _, _)| *sent == op.code());
                assert!(asked(Op::GetStorageInfo) && asked(Op::CloseSession), "{moment:?}");
                assert!(!asked(Op::GetObjectHandles) && !asked(Op::GetObject), "{moment:?}");
            }
        }
    }

    mod positive {
        use std::time::Duration;

        use commander_testing::hex_fixture;

        use super::{line, run, run_in};
        use crate::codes::Op;
        use crate::probe::Moment;
        use crate::probe::scripted_phone::{LARGEST, STORAGE, TestTime, odd_phone, phone};

        #[test]
        fn the_run_says_each_measurement_once() {
            let (read, lines) = run(&mut phone(vec![vec![STORAGE]]), Moment::Unlocked, None, Vec::new());
            assert_eq!(read, Ok(()));

            let labels: Vec<&str> = lines
                .iter()
                .filter(|line| !line.starts_with(' '))
                .map(|line| line.split(": ").next().unwrap())
                .collect();
            let mut expected = vec!["packet, bytes", "device info", "the first packet was the header alone"];
            expected.extend(["offers"; 21]);
            expected.extend([
                "other operations offered",
                "device info, cleaned",
                "session opened",
                "storages",
                "storage, its access and how full",
                "storage info, cleaned",
                "the folder's entries, by its handles",
                "one info per entry",
                "four property lists",
                "four property lists",
                "one info per entry",
                "an ordinary file has the property",
                "an ordinary file has the property",
                "an ordinary file has the property",
                "the largest file, bytes",
                "read in blocks",
                "read in blocks",
                "the smallest files whole",
                "a read stopped",
                "the cancel request",
                "status requests after it, and the last answer",
                "the next question is answered in the same session",
                "session closed",
                "a status request, nothing under way",
                "sends, and those not taken whole",
            ]);
            assert_eq!(labels, expected);
        }

        #[test]
        fn the_numbers_are_the_phones() {
            let (_, lines) = run(&mut phone(vec![vec![STORAGE]]), Moment::Unlocked, None, Vec::new());

            let largest = format!("the largest file, bytes: {LARGEST}");
            for expected in [
                "packet, bytes: 512",
                "other operations offered: 1",
                "storages: 1",
                "storage, its access and how full: read and write, 75 %",
                "the folder's entries, by its handles: 4, 0 ms",
                "one info per entry: asked, answered, time: 4, 4, 0 ms",
                "four property lists: their elements, as many as the handles, time: 4, 4, 4, 4, yes, 0 ms",
                "an ordinary file has the property: date, no",
                &largest,
                "the cancel request: taken",
                "a status request, nothing under way: 0x2001, 0 ms",
            ] {
                assert!(lines.iter().any(|line| line == expected), "{expected}\n{lines:#?}");
            }
            assert!(line(&lines, "the smallest files whole").contains(&format!(": 4, {}, ", LARGEST + 400)));
        }

        #[test]
        fn a_search_past_its_minute_takes_the_fullest_folder_so_far() {
            let time = TestTime::default();
            let slow = time.clone();
            let inner = move |op: u16, _: u32, params: &[u32]| {
                // The first folder is known by then, the fuller one inside it is not.
                if op == Op::GetObjectInfo.code() && params == [3] {
                    slow.pass(Duration::from_secs(61));
                }
                None
            };
            let mut link = odd_phone(vec![vec![STORAGE]], Box::new(inner));
            let (read, lines) = run_in(&time, &mut link, Moment::Unlocked, None, Vec::new());

            assert_eq!(read, Ok(()));
            line(&lines, "the search's minute is over");
            assert!(line(&lines, "the folder's entries").starts_with("the folder's entries, by its handles: 1, "));
        }

        #[test]
        fn the_folder_asked_for_is_listed() {
            let mut link = phone(vec![vec![STORAGE]]);
            let (_, lines) = run(&mut link, Moment::Unlocked, Some("CANARY-photos"), Vec::new());

            assert_eq!(line(&lines, "the folder asked for"), "the folder asked for was found: yes");
            assert_eq!(line(&lines, "the folder's entries"), "the folder's entries, by its handles: 1, 0 ms");
            assert_eq!(line(&lines, "no file to read"), "no file to read");
        }

        #[test]
        fn an_unlock_ends_the_wait_soon_after_its_storage() {
            let event = hex_fixture("event-storage-added").unwrap();
            let mut link = phone(vec![vec![], vec![STORAGE]]);
            let (_, lines) = run(&mut link, Moment::Locked, None, vec![event, vec![1, 2]]);

            assert_eq!(line(&lines, "event, its time"), "event, its time and its bytes: 0x4004, 0 ms, 16");
            assert!(lines.iter().any(|line| line.starts_with("event, its time and its bytes: no event")));
            assert_eq!(line(&lines, "events in the wait"), "events in the wait: 2");
            assert_eq!(line(&lines, "storages after the wait"), "storages after the wait: 1");
        }
    }
}
