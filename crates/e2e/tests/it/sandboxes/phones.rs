//! The phones of one case: simulated on a bus of their own, acted on by its steps, compared and checked after them; and
//! the one order of what a phone that goes or comes brings, whichever thread is the first.

use commander_app::Usb;
use commander_core::{Event, PanelId, ZoneKind, ZoneView};
use commander_sandbox::{
    Case, CaseKind, PhoneAbility, PhoneAct, PhoneExpected, PhoneFail, PhoneSpec, PhoneState, Step,
};
use commander_testing::{Ability, FakePhone, FakeUsbBus, Fault, Node, PhoneObject, PhoneOperation};

use crate::phones::support::simulated;

/// The free bytes of a storage that does not say them, and how much more each storage holds.
const ROOM: u64 = 1_000_000_000;

/// How a serial number of the fake and the key of a phone's zone begin, the latter with as many hexadecimal digits.
const SERIAL: &str = "FAKE-";
const KEY: &str = "phone:";
const KEY_DIGITS: usize = 16;

/// Whether `text` holds what no golden may: a serial number of a phone or the key of its zone. `My phone:<notice>` of a
/// `zones-changed` line is neither.
pub(crate) fn holds_a_key(text: &str) -> bool {
    let is_key = |rest: &str| rest.bytes().take(KEY_DIGITS).filter(u8::is_ascii_hexdigit).count() == KEY_DIGITS;
    text.contains(SERIAL) || text.split(KEY).skip(1).any(is_key)
}

/// The phones of one case on their bus.
pub(crate) struct CasePhones {
    bus: FakeUsbBus,
    phones: Vec<CasePhone>,
    before: Vec<String>,
}

struct CasePhone {
    spec: PhoneSpec,
    phone: FakePhone,
    shows: Shows,
    /// Its fault waits for its act.
    fault_waits: bool,
}

/// What the zones say of a phone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shows {
    /// Each of its storages.
    Storages,
    /// Itself, not ready.
    Itself,
    /// Why it cannot be used, after an answer that could not be read.
    ItsFailure,
    /// Nothing: it is not plugged in.
    Nothing,
}

impl CasePhone {
    fn of(spec: &PhoneSpec, bus: &FakeUsbBus) -> Self {
        let mut phone = spec.storages.iter().fold(FakePhone::new(&spec.name), |phone, storage| {
            let mut folders: Vec<&str> = storage.folders.iter().map(String::as_str).collect();
            // A folder before what is in it, or it would be made twice.
            folders.sort_unstable();
            let folders = folders.into_iter().map(Node::Folder);
            let files = storage.files.iter().map(|file| Node::File(&file.path, file.size));
            let nodes: Vec<Node<'_>> = folders.chain(files).collect();
            let free = storage.free.unwrap_or(ROOM);
            storage
                .second_entries
                .iter()
                .fold(phone.with_storage(&storage.name, free, free.saturating_add(ROOM), &nodes), |phone, entry| {
                    phone.with_second_entry(&format!("{}/{}", storage.name, entry.path), &entry.name)
                })
        });
        phone = spec.without.iter().fold(phone, |phone, ability| phone.without(ability_of(*ability)));
        if spec.drops_dates {
            phone = phone.dropping_dates();
        }
        if spec.ignores_case {
            phone = phone.ignoring_case();
        }
        phone = match spec.state {
            Some(PhoneState::Locked) => phone.locked(),
            Some(PhoneState::Charging) => phone.charging(),
            Some(PhoneState::Busy) | None => phone,
        };
        if spec.state == Some(PhoneState::Busy) {
            bus.hold(&phone);
        }
        if let Some(fail) = spec.fail {
            phone.fail(fault_of(fail));
        }
        bus.plug(&phone);
        let shows = if spec.state.is_none() { Shows::Storages } else { Shows::Itself };
        Self { spec: spec.clone(), phone, shows, fault_waits: spec.fail.is_some() }
    }

    /// What it shows now that its fault may have happened.
    fn shows_now(&self) -> Shows {
        if self.phone.bus().is_none() {
            Shows::Nothing
        } else if self.fault_waits && self.phone.unused_cues().is_empty() {
            Shows::ItsFailure
        } else {
            self.shows
        }
    }

    fn zones(&self) -> Vec<String> {
        self.spec.storages.iter().map(|storage| self.spec.zone_of(storage)).collect()
    }

    /// Whether `zones` say of it what it shows.
    fn is_told_by(&self, zones: &[ZoneView]) -> bool {
        let storages = self.zones();
        let mine = || zones.iter().filter(|zone| zone.name == self.spec.name || storages.contains(&zone.name));
        match self.shows {
            Shows::Storages => {
                mine().count() == storages.len()
                    && mine().all(|zone| zone.name != self.spec.name && zone.notice.is_none())
            }
            Shows::Itself => mine().any(|zone| zone.name == self.spec.name && zone.notice.is_some()),
            Shows::ItsFailure => mine().any(|zone| zone.notice.is_some()),
            Shows::Nothing => mine().next().is_none(),
        }
    }

    /// Its objects, one line each: the zone, the path, the size and the date, never the handle.
    fn lines(&self) -> Vec<String> {
        let storages = self.spec.storages.iter();
        let mut lines: Vec<String> = storages
            .flat_map(|storage| {
                let zone = self.spec.zone_of(storage);
                self.phone.objects(&storage.name).into_iter().map(move |object| {
                    let PhoneObject { path, size, modified, .. } = object;
                    let size = size.map_or("folder".to_owned(), |size| format!("size {size}"));
                    format!("{zone} {path} {size} @{}", modified.secs())
                })
            })
            .collect();
        lines.sort();
        lines
    }
}

impl CasePhones {
    /// Every phone of the case, built and plugged in.
    pub(crate) fn of(case: &Case) -> Self {
        let bus = FakeUsbBus::new();
        let phones = case.phones.iter().map(|spec| CasePhone::of(spec, &bus)).collect();
        let mut phones = Self { bus, phones, before: Vec::new() };
        phones.before = phones.lines();
        phones
    }

    /// The case has none.
    pub(crate) fn is_empty(&self) -> bool {
        self.phones.is_empty()
    }

    /// The bus as the app's host has it; an empty one for a case without phones.
    pub(crate) fn usb(&self) -> Usb {
        simulated(&self.bus)
    }

    /// Whether `zones` say of every phone what it shows now, and of no other one.
    pub(crate) fn are_told_by(&self, zones: &[ZoneView]) -> bool {
        self.phones.iter().all(|phone| phone.is_told_by(zones))
            && zones.iter().filter(|zone| zone.kind == ZoneKind::Phone).all(|zone| {
                self.phones.iter().any(|phone| phone.spec.name == zone.name || phone.zones().contains(&zone.name))
            })
    }

    /// Whether the fault of a phone changed what it shows since this was asked last.
    pub(crate) fn have_failed(&mut self) -> bool {
        let mut failed = false;
        for phone in &mut self.phones {
            let now = phone.shows_now();
            if now != phone.shows {
                (phone.shows, phone.fault_waits, failed) = (now, false, true);
            }
        }
        failed
    }

    /// Plays a step about a phone. One that changes nothing would be waited for in vain: it is the case's mistake.
    pub(crate) fn play(&mut self, step: &Step) -> Result<(), String> {
        let (name, shows, act): (_, _, fn(&FakeUsbBus, &FakePhone)) = match step {
            Step::Unplug { phone } => (phone, Shows::Nothing, FakeUsbBus::unplug),
            Step::Plug { phone } => (phone, Shows::Storages, FakeUsbBus::plug),
            Step::Unlock { phone } => (phone, Shows::Storages, FakeUsbBus::unlock),
            Step::AllowAccess { phone } => (phone, Shows::Storages, FakeUsbBus::allow_access),
            _ => return Err("the step is about no phone".to_owned()),
        };
        let phone = self.phones.iter_mut().find(|phone| phone.spec.name == *name);
        let phone = phone.ok_or_else(|| format!("no phone is named `{name}`"))?;
        if phone.shows == shows {
            return Err(format!("`{name}` is so already"));
        }
        act(&self.bus, &phone.phone);
        phone.shows = shows;
        Ok(())
    }

    /// How many times the app opened the phone of `step` so far, once a step brought its storages: one whose files were
    /// allowed in the same session was opened once, one that left USB for it twice. The zones look the same after both.
    pub(crate) fn opened_line(&self, step: &Step) -> Option<String> {
        let (Step::Plug { phone } | Step::Unlock { phone } | Step::AllowAccess { phone }) = step else { return None };
        let of = self.phones.iter().find(|known| known.spec.name == *phone)?;
        Some(format!("phone {phone} opened={}", self.bus.opened(&of.phone)))
    }

    fn lines(&self) -> Vec<String> {
        self.phones.iter().flat_map(CasePhone::lines).collect()
    }

    /// `judge` for the phones: a negative case leaves every object (path, size, date) as it was.
    pub(crate) fn judge(&self, kind: CaseKind) -> Result<String, String> {
        let mut gone = self.before.clone();
        let mut new = Vec::new();
        for line in self.lines() {
            match gone.iter().position(|before| *before == line) {
                Some(at) => drop(gone.remove(at)),
                None => new.push(line),
            }
        }
        if gone.is_empty() && new.is_empty() {
            return Ok("phones unchanged".to_owned());
        }
        let gone = gone.iter().map(|line| format!("    - {line}"));
        let lines: Vec<String> = gone.chain(new.iter().map(|line| format!("    + {line}"))).collect();
        match kind {
            CaseKind::Negative => Err(format!("a negative case changed a phone:\n{}", lines.join("\n"))),
            CaseKind::Positive => Ok(format!("phones changed\n{}", lines.join("\n"))),
        }
    }

    /// One expectation: its report text (`My phone — Internal DCIM/a.jpg size 3`), or what was found instead.
    pub(crate) fn check(&self, expected: &PhoneExpected) -> Result<String, String> {
        let PhoneExpected { zone, path, size, text, folder, absent } = expected;
        let found = self.phones.iter().find_map(|phone| phone.spec.storage_of(zone).map(|storage| (phone, storage)));
        let (phone, storage) = found.ok_or_else(|| format!("no phone has the zone `{zone}`"))?;
        let objects = phone.phone.objects(&storage.name);
        let there: Vec<Option<u64>> =
            objects.iter().filter(|object| object.path == *path).map(|object| object.size).collect();
        let (said, holds) = if let Some(size) = size {
            (format!("size {size}"), there.contains(&Some(*size)))
        } else if let Some(text) = text {
            let content = phone.phone.content(&format!("{}/{path}", storage.name));
            (format!("text {text:?}"), content.as_deref() == Some(text.as_bytes()))
        } else if *folder == Some(true) {
            ("folder".to_owned(), there.contains(&None))
        } else if *absent == Some(true) {
            ("absent".to_owned(), there.is_empty())
        } else {
            return Err(format!("{zone} {path}: the expectation says nothing"));
        };
        let report = format!("{zone} {path} {said}");
        if holds {
            return Ok(report);
        }
        let found: Vec<String> = there
            .iter()
            .map(|size| size.map_or("a folder".to_owned(), |size| format!("a file of {size} bytes")))
            .collect();
        let found = if found.is_empty() { "nothing".to_owned() } else { found.join(" and ") };
        Err(format!("expected {report}, found {found}"))
    }

    /// `FakePhone::assert_kept` of every phone: a case fails when a rule was broken or its `fail` never happened.
    #[track_caller]
    pub(crate) fn assert_kept(&self) {
        self.phones.iter().for_each(|phone| phone.phone.assert_kept());
    }

    /// The case failed already: what its phones still wait for is not what went wrong.
    pub(crate) fn forget_cues(&self) {
        self.phones.iter().for_each(|phone| phone.phone.forget_cues());
    }
}

fn ability_of(ability: PhoneAbility) -> Ability {
    match ability {
        PhoneAbility::Rename => Ability::Rename,
        PhoneAbility::Move => Ability::Move,
        PhoneAbility::PartialReads => Ability::PartialReads,
        PhoneAbility::Edits => Ability::Edits,
        PhoneAbility::PropertyValues => Ability::PropertyValues,
        PhoneAbility::PropertyList => Ability::PropertyList,
        PhoneAbility::Send => Ability::Send,
        PhoneAbility::Delete => Ability::Delete,
    }
}

fn fault_of(fail: PhoneFail) -> Fault {
    match fail {
        PhoneFail::Unplug { on, after } => Fault::UnplugAfter { operation: operation_of(on), bytes: after },
        PhoneFail::Malformed { on } => Fault::Malformed { operation: operation_of(on) },
    }
}

fn operation_of(act: PhoneAct) -> PhoneOperation {
    match act {
        PhoneAct::List => PhoneOperation::GetObjectHandles,
        PhoneAct::Read => PhoneOperation::GetPartialObject64,
        PhoneAct::Send => PhoneOperation::SendObject,
        PhoneAct::Delete => PhoneOperation::DeleteObject,
        PhoneAct::Rename => PhoneOperation::SetPropertyValue,
        PhoneAct::Move => PhoneOperation::MoveObject,
    }
}

/// The events of a step in which a phone went, came or failed, in one order whichever thread was the first: the
/// question's close, the operation's, the zones as they are in the end, the left panel's, the right one's. What a panel
/// of `went_home` still said of the place that is gone is left out.
pub(crate) fn in_order(
    events: Vec<Event>,
    went_home: impl Fn(PanelId) -> bool,
    at_home: impl Fn(&Event) -> bool,
) -> Vec<Event> {
    let rank = |event: &Event| match event {
        Event::QuestionClosed { .. } => 0,
        Event::ZonesChanged { .. } => 2,
        Event::PanelChanged { panel: PanelId::Left, .. } | Event::OpenFailed { panel: PanelId::Left, .. } => 3,
        Event::PanelChanged { .. } | Event::OpenFailed { .. } => 4,
        _ => 1,
    };
    let last_zones = events.iter().rposition(|event| matches!(event, Event::ZonesChanged { .. }));
    let first_at_home = |wanted: PanelId| {
        events
            .iter()
            .position(|event| matches!(event, Event::PanelChanged { panel, .. } if *panel == wanted) && at_home(event))
    };
    let homes = [PanelId::Left, PanelId::Right].map(|panel| (panel, first_at_home(panel).filter(|_| went_home(panel))));
    let is_kept = |at: usize, event: &Event| match event {
        Event::ZonesChanged { .. } => Some(at) == last_zones,
        Event::PanelChanged { panel, .. } | Event::OpenFailed { panel, .. } => {
            homes.iter().all(|(home, first)| home != panel || first.is_none_or(|first| at >= first))
        }
        _ => true,
    };
    let kept: Vec<bool> = events.iter().enumerate().map(|(at, event)| is_kept(at, event)).collect();
    let mut kept: Vec<Event> = events.into_iter().zip(kept).filter_map(|(event, kept)| kept.then_some(event)).collect();
    kept.sort_by_key(rank);
    kept
}
