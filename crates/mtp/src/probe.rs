//! The probes: what a real phone answers, run by hand (docs/testing.md, "Measurements").
//!
//! Nothing here opens a phone unless the environment says so, and no line of the output can hold a text of the phone's.

mod answers;
#[cfg(not(debug_assertions))]
mod basics;
mod cleaning;
#[cfg(not(debug_assertions))]
mod counter;
mod fence;
#[cfg(not(debug_assertions))]
mod ground;
mod listing;
#[cfg(not(debug_assertions))]
mod parts;
mod reading;
mod report;
mod scripted_phone;
mod speed;
mod turn;
mod watched;
#[cfg(not(debug_assertions))]
mod writable_phone;
#[cfg(not(debug_assertions))]
mod writing;

use std::io::Write;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use commander_core::{PhoneInterface, UsbBus, UsbError, UsbEvents, UsbId, UsbLink, UsbPhone};

use crate::error::MtpError;
use crate::usb::NusbBus;
use crate::usb::descriptors::{SeenPipe, class_of, pipes_of};
use fence::is_plain_name;
use reading::{next_session, read_the_phone};
use report::{Report, Value};

/// How to run it, said when a word is missing.
const HOW: &str = "this test opens the phone plugged in. Run it by hand with COMMANDER_PROBE=read and \
    COMMANDER_PROBE_MOMENT=unlocked, fresh-plug, locked, charging or camera-opened; COMMANDER_PROBE_FOLDER is optional \
    (docs/testing.md, \"Measurements\")";
/// How to run the writing one.
const HOW_TO_WRITE: &str = "this test writes to the phone plugged in, in a folder the user made for it. Run it by hand, \
    in release, with the user's go-ahead, with COMMANDER_PROBE=write, COMMANDER_PROBE_FOLDER=<the folder's name> and \
    COMMANDER_PROBE_PART=basics, cancel, speed, locked, large, unplug or replug (docs/testing.md, \"Measurements\")";
/// The claim: five times, one second apart.
const CLAIMS: Tries = Tries { most: 5, apart: Duration::from_secs(1) };
/// The claim after our own release, which the system does in its own time: often, so the time it takes is seen.
const CLAIMS_AGAIN: Tries = Tries { most: 50, apart: Duration::from_millis(100) };

type Opened = (Box<dyn UsbLink>, Box<dyn UsbEvents>);

/// Which probe was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum What {
    Read,
    Write,
}

impl What {
    fn of(environment: &dyn Fn(&str) -> Option<String>) -> Option<Self> {
        match environment("COMMANDER_PROBE").as_deref() {
            Some("read") => Some(Self::Read),
            Some("write") => Some(Self::Write),
            _ => None,
        }
    }
}

/// What the user did before the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Moment {
    Unlocked,
    FreshPlug,
    Locked,
    Charging,
    CameraOpened,
}

impl Moment {
    const ALL: [Self; 5] = [Self::Unlocked, Self::FreshPlug, Self::Locked, Self::Charging, Self::CameraOpened];

    fn name(self) -> &'static str {
        match self {
            Self::Unlocked => "unlocked",
            Self::FreshPlug => "fresh-plug",
            Self::Locked => "locked",
            Self::Charging => "charging",
            Self::CameraOpened => "camera-opened",
        }
    }

    /// Whether folders are listed and files read; the other moments ask only who holds the phone and what it shows.
    pub(crate) fn is_whole(self) -> bool {
        self == Self::Unlocked
    }
}

/// What the person running the reading probe asked for, from the environment; `Err` says what is missing.
pub(crate) struct Asked {
    pub(crate) moment: Moment,
    /// From the storage's root; never printed.
    pub(crate) folder: Option<String>,
}

impl Asked {
    fn read(environment: &dyn Fn(&str) -> Option<String>) -> Result<Self, &'static str> {
        if What::of(environment) != Some(What::Read) {
            return Err(HOW);
        }
        let moment = environment("COMMANDER_PROBE_MOMENT").ok_or(HOW)?;
        let moment = Moment::ALL.into_iter().find(|known| known.name() == moment).ok_or(HOW)?;
        Ok(Self { moment, folder: environment("COMMANDER_PROBE_FOLDER") })
    }
}

/// A part of the writing probe, a run of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Basics,
    Cancel,
    Speed,
    Locked,
    Large,
    Unplug,
    Replug,
}

impl Part {
    pub(crate) const ALL: [Self; 7] =
        [Self::Basics, Self::Cancel, Self::Speed, Self::Locked, Self::Large, Self::Unplug, Self::Replug];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Basics => "basics",
            Self::Cancel => "cancel",
            Self::Speed => "speed",
            Self::Locked => "locked",
            Self::Large => "large",
            Self::Unplug => "unplug",
            Self::Replug => "replug",
        }
    }
}

/// What the person running the writing probe asked for; `Err` says what is missing.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct AskedToWrite {
    pub(crate) part: Part,
    /// The folder the user made for it at the storage's root; never printed.
    pub(crate) folder: String,
}

impl AskedToWrite {
    fn read(environment: &dyn Fn(&str) -> Option<String>) -> Result<Self, &'static str> {
        if What::of(environment) != Some(What::Write) {
            return Err(HOW_TO_WRITE);
        }
        let part = environment("COMMANDER_PROBE_PART").ok_or(HOW_TO_WRITE)?;
        let part = Part::ALL.into_iter().find(|known| known.name() == part).ok_or(HOW_TO_WRITE)?;
        let folder = environment("COMMANDER_PROBE_FOLDER").filter(|name| is_plain_name(name)).ok_or(HOW_TO_WRITE)?;
        Ok(Self { part, folder })
    }
}

/// What a run needs besides the bus: the time, a wait, and the descriptors the ports do not carry.
struct Around<'a> {
    clock: &'a dyn Fn() -> Duration,
    wait: &'a dyn Fn(Duration),
    class: &'a dyn Fn(UsbId) -> Option<(u8, u8, u8)>,
    pipes: &'a dyn Fn(UsbId) -> Option<Vec<SeenPipe>>,
}

struct Tries {
    most: u64,
    apart: Duration,
}

/// The one phone that shows its files or its debugging interface, or why there is none to probe.
pub(crate) fn the_phone(bus: &dyn UsbBus, report: &mut Report) -> Option<UsbPhone> {
    let (files, debugging): (Vec<UsbPhone>, Vec<UsbPhone>) =
        bus.phones().into_iter().partition(|phone| matches!(phone.shows, PhoneInterface::Files { .. }));
    let counts = [Value::count(files.len()), Value::count(debugging.len())];
    report.say("phones that show files, and debugging alone", &counts);
    let [phone] = <[UsbPhone; 1]>::try_from(if files.is_empty() { debugging } else { files })
        .map_err(|_| report.say("the probe needs exactly one phone: nothing was opened", &[]))
        .ok()?;
    Some(phone)
}

/// The whole run: the phone, its claim, what it answers, and the claim once more.
fn probe(bus: &dyn UsbBus, asked: &Asked, around: &Around<'_>, report: &mut Report) {
    report.say("the reading probe, at the moment", &[Value::Word(asked.moment.name())]);
    let Some(phone) = the_phone(bus, report) else { return };
    if phone.shows == PhoneInterface::Debugging {
        report.say("it shows the debugging interface alone: nothing to claim", &[]);
        return;
    }
    if let Some((class, subclass, protocol)) = (around.class)(phone.id) {
        let numbers = [class, subclass, protocol].map(|number| Value::Count(number.into()));
        report.say("it shows files, on an interface of the class", &numbers);
    }
    let opened = claim(bus, phone.id, &CLAIMS, "the claim: tries, time", around, report);
    // After the claim, so that nothing but the claim itself is measured by it.
    if let Some(pipes) = (around.pipes)(phone.id) {
        report.say("endpoints", &[Value::count(pipes.len())]);
        for pipe in pipes.iter().filter(|pipe| pipe.interrupt) {
            report.say("the event pipe's packet, bytes", &[Value::count(pipe.packet)]);
        }
    }
    let Some((link, mut events)) = opened else { return };
    let read = read_the_phone(link, events.as_mut(), asked, around.clock, report);
    drop(events);
    if read == Err(MtpError::Link(UsbError::Gone)) {
        return;
    }

    // It was ours a moment ago: busy at first and free soon after is our own release, busy to the end another program.
    let Some((link, _events)) = claim(bus, phone.id, &CLAIMS_AGAIN, "claimed again: tries, time", around, report)
    else {
        return;
    };
    next_session(link, read, around.clock, report);
    report.say("done", &[]);
}

fn claim(
    bus: &dyn UsbBus,
    phone: UsbId,
    tries: &Tries,
    label: &'static str,
    around: &Around<'_>,
    report: &mut Report,
) -> Option<Opened> {
    let start = (around.clock)();
    let mut count = 1;
    let opened = loop {
        match bus.open(phone) {
            Err(UsbError::Busy) if count < tries.most => (around.wait)(tries.apart),
            opened => break opened,
        }
        count += 1;
    };
    let took = Value::time((around.clock)().saturating_sub(start));
    let word = opened.as_ref().map_or_else(|error| Value::error((*error).into()), |_| Value::Word("taken"));
    report.say(label, &[word, Value::Count(count), took]);
    opened.ok()
}

/// Prints a line. `println!` panics when nobody reads the output any more, and the session would be left open.
fn shown(line: &str) {
    let _ = writeln!(std::io::stdout(), "{line}");
}

#[test]
#[ignore = "opens the phone plugged in; run by hand (plan 023)"]
fn reads_the_phone() {
    let asked = Asked::read(&from_the_environment).unwrap();
    in_real_time(|around| probe(&NusbBus::new(), &asked, around, &mut Report::new(shown)));
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "writes to the phone plugged in; run by hand with the user's go-ahead (plan 023)"]
fn writes_in_its_own_folder() {
    let asked = AskedToWrite::read(&from_the_environment).unwrap();
    in_real_time(|around| {
        writing::write(&NusbBus::new(), &asked, &parts::REAL, around, &mut Report::new(shown));
    });
}

fn from_the_environment(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// A run with the Mac's clock and the real descriptors.
fn in_real_time(run: impl FnOnce(&Around<'_>)) {
    let start = Instant::now();
    // Nobody sends on it: a wait is its limit.
    let (_silent, nothing) = mpsc::channel::<()>();
    let around = Around {
        clock: &|| start.elapsed(),
        wait: &|time| {
            let _ = nothing.recv_timeout(time);
        },
        class: &class_of,
        pipes: &pipes_of,
    };
    run(&around);
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::sync::Mutex;

    use commander_core::{PhoneInterface, UsbBus, UsbError, UsbId, UsbPhone};

    use super::scripted_phone::{STORAGE, ScriptedEvents, TestTime, phone};
    use super::{Around, Asked, Moment, Opened, Report, SeenPipe, probe};
    use crate::session::scripted_link::ScriptedLink;

    /// A bus with `phones`; each opening gives the next of `openings`, a scripted phone for `Ok`.
    struct ScriptedBus {
        phones: Vec<UsbPhone>,
        openings: Mutex<VecDeque<Result<(), UsbError>>>,
        /// The links given in place of the ordinary phone's, the first first.
        links: Mutex<VecDeque<ScriptedLink>>,
        time: TestTime,
    }

    impl ScriptedBus {
        fn new(shows: &[PhoneInterface], openings: &[Result<(), UsbError>]) -> Self {
            let phones = shows.iter().zip(1..).map(|(shows, id)| UsbPhone {
                id: UsbId::new(id),
                vendor: 0x1234,
                product: 0x5678,
                serial: Some("serial CANARY".to_owned()),
                maker: Some("maker CANARY".to_owned()),
                model: Some("model CANARY".to_owned()),
                shows: *shows,
            });
            let openings = Mutex::new(openings.iter().copied().collect());
            Self { phones: phones.collect(), openings, links: Mutex::default(), time: TestTime::default() }
        }
    }

    impl UsbBus for ScriptedBus {
        fn phones(&self) -> Vec<UsbPhone> {
            self.phones.clone()
        }

        fn watch(&self, _changed: Box<dyn Fn() + Send + Sync>) {}

        fn look_again(&self) {}

        fn open(&self, _phone: UsbId) -> Result<Opened, UsbError> {
            self.openings.lock().unwrap().pop_front().expect("an opening nobody expected")?;
            let link = self.links.lock().unwrap().pop_front().unwrap_or_else(|| phone(vec![vec![STORAGE]]));
            Ok((Box::new(link), Box::new(ScriptedEvents::new(&self.time, Vec::new()))))
        }
    }

    /// The lines of a run at `moment`.
    fn run(bus: &ScriptedBus, moment: Moment) -> Vec<String> {
        let mut report = Report::new(|_| {});
        let around = Around {
            clock: &|| bus.time.now(),
            wait: &|time| bus.time.pass(time),
            class: &|_| Some((6, 1, 1)),
            pipes: &|_| {
                Some(vec![SeenPipe { interrupt: false, packet: 512 }, SeenPipe { interrupt: true, packet: 28 }])
            },
        };
        probe(bus, &Asked { moment, folder: None }, &around, &mut report);
        assert!(bus.openings.lock().unwrap().is_empty());
        report.lines().to_vec()
    }

    const FILES: PhoneInterface = PhoneInterface::Files { number: 0 };

    mod negative {
        use commander_core::{PhoneInterface, UsbError};

        use super::{FILES, ScriptedBus, run};
        use crate::codes::{OK, Op};
        use crate::probe::scripted_phone::{STORAGE, odd_phone};
        use crate::probe::{Asked, AskedToWrite, HOW, HOW_TO_WRITE, Moment};
        use crate::session::scripted_link::{ScriptedLink, Transfer, answered};

        /// The environment of `pairs`.
        fn asked(pairs: &[(&str, &str)]) -> Result<Asked, &'static str> {
            Asked::read(&|name| pairs.iter().find(|(key, _)| *key == name).map(|(_, value)| (*value).to_owned()))
        }

        #[test]
        fn without_its_word_the_probe_opens_nothing() {
            let moment = ("COMMANDER_PROBE_MOMENT", "unlocked");
            for pairs in [
                &[][..],
                &[moment],
                &[("COMMANDER_PROBE", "read")],
                &[("COMMANDER_PROBE", "write"), moment],
                &[("COMMANDER_PROBE", ""), moment],
                &[("COMMANDER_PROBE", "read"), ("COMMANDER_PROBE_MOMENT", "later")],
            ] {
                // Without an `Asked` there is no run, and so no bus.
                assert_eq!(asked(pairs).err(), Some(HOW), "{pairs:?}");
            }
        }

        #[test]
        fn a_write_without_a_folder_or_a_part_opens_nothing() {
            let word = ("COMMANDER_PROBE", "write");
            let (folder, part) = (("COMMANDER_PROBE_FOLDER", "probe"), ("COMMANDER_PROBE_PART", "basics"));
            for pairs in [
                &[][..],
                &[folder, part],
                &[word],
                &[word, folder],
                &[word, part],
                &[("COMMANDER_PROBE", "read"), folder, part],
                &[("COMMANDER_PROBE", "Write"), folder, part],
                &[word, folder, ("COMMANDER_PROBE_PART", "all")],
                &[word, part, ("COMMANDER_PROBE_FOLDER", "")],
                &[word, part, ("COMMANDER_PROBE_FOLDER", "..")],
                &[word, part, ("COMMANDER_PROBE_FOLDER", "DCIM/Camera")],
            ] {
                let asked = AskedToWrite::read(&|name| {
                    pairs.iter().find(|(key, _)| *key == name).map(|(_, value)| (*value).to_owned())
                });
                // Without an `AskedToWrite` there is no run, and so no bus.
                assert_eq!(asked.err(), Some(HOW_TO_WRITE), "{pairs:?}");
            }
        }

        #[test]
        fn two_phones_are_said_and_not_opened() {
            let lines = run(&ScriptedBus::new(&[FILES, FILES], &[]), Moment::Unlocked);

            assert_eq!(
                lines[1..],
                [
                    "phones that show files, and debugging alone: 2, 0",
                    "the probe needs exactly one phone: nothing was opened"
                ]
            );
        }

        #[test]
        fn a_phone_that_shows_no_files_is_not_opened() {
            let lines = run(&ScriptedBus::new(&[PhoneInterface::Debugging], &[]), Moment::Charging);

            assert_eq!(lines.last().unwrap(), "it shows the debugging interface alone: nothing to claim");
        }

        #[test]
        fn a_phone_that_stays_busy_is_tried_five_times() {
            let lines = run(&ScriptedBus::new(&[FILES], &[Err(UsbError::Busy); 5]), Moment::FreshPlug);

            assert!(lines.contains(&"the claim: tries, time: busy, 5, 4000 ms".to_owned()), "{lines:#?}");
            assert_eq!(lines.last().unwrap(), "the event pipe's packet, bytes: 28");
        }

        /// A phone that never answers `OpenSession`.
        fn never_opens(before: Vec<Transfer>) -> ScriptedLink {
            let mut before = Some(before);
            odd_phone(
                vec![vec![STORAGE]],
                Box::new(move |op, transaction, _| {
                    let late = before.take();
                    if op == Op::OpenSession.code() {
                        return Some(late.unwrap_or_default());
                    }
                    let mut late = late.filter(|late| !late.is_empty())?;
                    late.push(answered(OK, transaction, &[]));
                    Some(late)
                }),
            )
        }

        #[test]
        fn a_late_answer_to_the_first_opening_never_passes_for_the_second() {
            let bus = ScriptedBus::new(&[FILES], &[Ok(()), Ok(())]);
            // The first opening's answer, number 0, comes when the phone is claimed again.
            let scripted = [never_opens(Vec::new()), never_opens(vec![answered(OK, 0, &[])])];
            *bus.links.lock().unwrap() = scripted.into();

            let lines = run(&bus, Moment::Locked);

            assert!(lines.contains(&"the next session opens: timed out".to_owned()), "{lines:#?}");
            assert!(lines.contains(&"the next session closes: yes".to_owned()), "{lines:#?}");
        }

        #[test]
        fn a_phone_that_is_never_in_step_again_is_not_opened_a_second_time() {
            let bus = ScriptedBus::new(&[FILES], &[Ok(()), Ok(())]);
            let silent = || ScriptedLink::new(512, Vec::new());
            *bus.links.lock().unwrap() = [silent(), silent()].into();

            let lines = run(&bus, Moment::Locked);

            let last = "the phone answers no closing by its number: no next session was tried";
            assert!(lines.contains(&last.to_owned()), "{lines:#?}");
        }

        #[test]
        fn a_phone_taken_by_another_after_the_run_is_said() {
            let openings = [&[Ok(())][..], &[Err(UsbError::Busy); 50]].concat();
            let lines = run(&ScriptedBus::new(&[FILES], &openings), Moment::FreshPlug);

            assert_eq!(lines.last().unwrap(), "claimed again: tries, time: busy, 50, 4900 ms");
        }
    }

    mod positive {
        use commander_core::UsbError;

        use super::{FILES, ScriptedBus, run};
        use crate::probe::{AskedToWrite, Moment, Part};

        #[test]
        fn a_write_is_its_part_and_its_folder() {
            for part in Part::ALL {
                let asked = AskedToWrite::read(&|name| match name {
                    "COMMANDER_PROBE" => Some("write".to_owned()),
                    "COMMANDER_PROBE_FOLDER" => Some("my probe".to_owned()),
                    "COMMANDER_PROBE_PART" => Some(part.name().to_owned()),
                    _ => None,
                });
                assert_eq!(asked, Ok(AskedToWrite { part, folder: "my probe".to_owned() }));
            }
        }

        #[test]
        fn our_own_release_is_told_apart_from_a_holder() {
            let openings = [Ok(()), Err(UsbError::Busy), Err(UsbError::Busy), Ok(())];
            let lines = run(&ScriptedBus::new(&[FILES], &openings), Moment::FreshPlug);

            assert!(lines.contains(&"claimed again: tries, time: taken, 3, 200 ms".to_owned()), "{lines:#?}");
            assert_eq!(
                lines[lines.len() - 3..],
                ["the next session opens: yes", "the next session closes: yes", "done"]
            );
        }

        #[test]
        fn a_whole_run_says_the_interface_and_the_claim_first() {
            let lines = run(&ScriptedBus::new(&[FILES], &[Ok(()), Ok(())]), Moment::Unlocked);

            assert_eq!(
                lines[..6],
                [
                    "the reading probe, at the moment: unlocked",
                    "phones that show files, and debugging alone: 1, 0",
                    "it shows files, on an interface of the class: 6, 1, 1",
                    "the claim: tries, time: taken, 1, 0 ms",
                    "endpoints: 2",
                    "the event pipe's packet, bytes: 28",
                ]
            );
        }
    }
}
