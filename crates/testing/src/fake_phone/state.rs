//! The whole of a phone behind its one lock: how it was built, where it is plugged in, its session and its events.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Weak;

use commander_core::Timestamp;

use super::conversation::Running;
use super::fault::{Ability, Cues, PhoneOperation};
use super::tree::Tree;
use super::{PhoneCall, wire};
use crate::fake_usb_bus::Inner as Bus;

/// The most bytes of one transfer of events: the longest event.
const EVENT_ROOM: usize = 24;

/// The names of the cues that hold from now on.
pub(super) const KEEPS_PARTIAL: &str = "KeepsPartial";
pub(super) const NO_CANCEL: &str = "NoCancel";

pub(super) const OBJECT_ADDED: u16 = 0x4002;
pub(super) const OBJECT_REMOVED: u16 = 0x4003;
pub(super) const STORE_ADDED: u16 = 0x4004;
pub(super) const STORE_REMOVED: u16 = 0x4005;
pub(super) const OBJECT_CHANGED: u16 = 0x4007;

/// How the phone behaves, as the test built it.
#[expect(clippy::struct_excessive_bools, reason = "each is one habit of a phone, on or off by itself")]
pub(super) struct Habits {
    pub(super) keeps_dates: bool,
    /// The minutes its clock is ahead of UTC.
    pub(super) zone: i32,
    /// `GetStorageInfo` says fixed memory, as the first phone does, and not removable.
    pub(super) fixed_memory: bool,
    pub(super) says_when_made: bool,
    /// In a property list of a folder its own entry comes last.
    pub(super) own_entry_last: bool,
    /// The event of a changed object is offered and sent.
    pub(super) tells_changes: bool,
    /// An object's info says its storage.
    pub(super) names_storages: bool,
    pub(super) storages_late: bool,
    pub(super) leaves_as_failed: bool,
    pub(super) splits_headers: bool,
    pub(super) empty_packets: bool,
    pub(super) keeps_partial: bool,
    pub(super) ignores_cancel: bool,
    /// What was under way when a link was dropped goes on until it is cancelled.
    pub(super) stays_in_the_middle: bool,
    /// The most bytes of one answer to a question for a part of a file.
    pub(super) most_of_a_part: u32,
    /// Events that wait come joined, as in packets that each of them fills.
    pub(super) joins_events: bool,
    /// To how many status requests after a cancel it says that it is busy.
    pub(super) busy_answers: u32,
}

/// One plug of the phone into a bus.
pub(super) struct Plug {
    pub(super) id: u64,
    pub(super) bus: Weak<Bus>,
    /// Which halves of the claim live.
    pub(super) link: bool,
    pub(super) events: bool,
}

pub(super) struct Session {
    /// The number of the last transaction.
    pub(super) last: u32,
    /// The storages come with the first question for them.
    pub(super) storages_late: bool,
    /// The objects open for editing.
    pub(super) edited: BTreeMap<u32, Edited>,
    pub(super) announced: Option<Announcement>,
}

pub(super) struct Edited {
    /// What the phone says of its size until the edit ends: a guess, the harder one.
    pub(super) size_before: u64,
    /// The client asked to end it, or cannot any more: a refused end leaves it open on the phone.
    pub(super) is_asked_to_end: bool,
}

/// The object `SendObjectInfo` announced.
pub(super) struct Announcement {
    pub(super) handle: u32,
    pub(super) storage: u32,
    pub(super) parent: u32,
    pub(super) name: Vec<u16>,
    pub(super) modified: Timestamp,
    /// `None` for "more than a `u32` tells": any number may come.
    pub(super) size: Option<u64>,
}

#[expect(clippy::struct_excessive_bools, reason = "each is one state of the phone, apart from the others")]
pub(super) struct State {
    pub(super) model: String,
    pub(super) serial: Option<String>,
    pub(super) packet: usize,
    pub(super) taken_away: BTreeSet<Ability>,
    pub(super) habits: Habits,
    pub(super) tree: Tree,
    pub(super) charging: bool,
    pub(super) locked: bool,
    /// After the next plug the handles are as before.
    pub(super) keeps_handles: bool,
    plugged_before: bool,

    pub(super) plug: Option<Plug>,
    pub(super) held: bool,
    pub(super) opened: usize,
    /// The bus it just left by itself, to be told once the lock is free.
    pub(super) left: Option<Weak<Bus>>,

    pub(super) session: Option<Session>,
    pub(super) running: Option<Running>,
    /// What runs is of a link that was dropped: no command is taken, until a cancel request.
    pub(super) is_in_the_middle: bool,
    /// It answers nothing until the next plug.
    pub(super) silent: bool,
    /// How many more status requests are told that it is busy with a cancel.
    pub(super) busy: u32,
    /// The length of the buffer of a `receive` that timed out.
    pub(super) under_way: Option<usize>,

    pub(super) cues: Cues,
    /// The cues that hold from now on and have done nothing yet.
    pub(super) unused: BTreeSet<&'static str>,
    /// The cues whose operation came and that changed nothing there.
    pub(super) wasted: Vec<String>,
    pub(super) calls: Vec<PhoneCall>,
    pub(super) broken_rules: Vec<String>,

    events: VecDeque<Vec<u8>>,
    /// What is left of joined events once a transfer was full.
    rest_of_events: Vec<u8>,
    pub(super) events_held: bool,
    pub(super) eventless: bool,
    /// The next wait for an event fails, the phone staying where it is.
    pub(super) events_fail: bool,
}

impl State {
    pub(super) fn new(model: &str) -> Self {
        let habits = Habits {
            keeps_dates: true,
            zone: 0,
            fixed_memory: false,
            says_when_made: false,
            own_entry_last: false,
            tells_changes: true,
            names_storages: true,
            storages_late: false,
            leaves_as_failed: false,
            splits_headers: false,
            empty_packets: true,
            keeps_partial: false,
            ignores_cancel: false,
            stays_in_the_middle: false,
            most_of_a_part: u32::MAX,
            joins_events: false,
            busy_answers: 1,
        };
        Self {
            model: model.to_owned(),
            serial: Some(format!("FAKE-{model}")),
            packet: 512,
            taken_away: BTreeSet::new(),
            habits,
            tree: Tree::new(model),
            charging: false,
            locked: false,
            keeps_handles: false,
            plugged_before: false,
            plug: None,
            held: false,
            opened: 0,
            left: None,
            session: None,
            running: None,
            is_in_the_middle: false,
            silent: false,
            busy: 0,
            under_way: None,
            cues: Cues::default(),
            unused: BTreeSet::new(),
            wasted: Vec::new(),
            calls: Vec::new(),
            broken_rules: Vec::new(),
            events: VecDeque::new(),
            rest_of_events: Vec::new(),
            events_held: false,
            eventless: false,
            events_fail: false,
        }
    }

    pub(super) fn operations(&self) -> Vec<PhoneOperation> {
        PhoneOperation::KNOWN.into_iter().filter(|operation| self.offers(*operation)).collect()
    }

    pub(super) fn offers(&self, operation: PhoneOperation) -> bool {
        let taken_away = operation.ability().is_some_and(|ability| self.taken_away.contains(&ability));
        !taken_away && !matches!(operation, PhoneOperation::Other(_))
    }

    pub(super) fn broke(&mut self, rule: impl Into<String>) {
        self.broken_rules.push(rule.into());
    }

    /// The test asked for what can not be: said where every test looks.
    pub(super) fn misused(&mut self, what: &str) {
        self.broke(format!("the test: {what}"));
    }

    pub(super) fn is_plugged_as(&self, id: u64) -> bool {
        self.plug.as_ref().is_some_and(|plug| plug.id == id)
    }

    /// It is on USB, with no claim. Unless it is the first time or the test says otherwise, every handle moved on by one.
    pub(super) fn arrive(&mut self, id: u64, bus: Weak<Bus>) {
        self.plug = Some(Plug { id, bus, link: false, events: false });
        if std::mem::replace(&mut self.plugged_before, true) && !std::mem::take(&mut self.keeps_handles) {
            self.tree.move_handles_on();
        }
    }

    /// Every cue that still waits or that was spent without any effect.
    pub(super) fn unused_cues(&self) -> Vec<String> {
        let waiting = self.cues.waiting().into_iter().chain(self.running.iter().flat_map(Running::unused_cues));
        let standing = self.unused.iter().map(|cue| format!("{cue} changed nothing"));
        let handles = self.keeps_handles.then(|| "keeping_handles still waits for a plug".to_owned());
        let events = self.events_fail.then(|| "fail_events: no event was waited for".to_owned());
        waiting.chain(events).chain(self.wasted.iter().cloned()).chain(standing).chain(handles).collect()
    }

    /// Gives what waited, to be dropped with no lock held: an act may hold what asks the phone as it goes.
    pub(super) fn forget_cues(&mut self) -> Cues {
        self.unused.clear();
        self.wasted.clear();
        self.keeps_handles = false;
        self.events_fail = false;
        if let Some(running) = &mut self.running {
            running.forget_cues();
        }
        std::mem::take(&mut self.cues)
    }

    /// It is no longer on USB: what was under way is cut, the session is over.
    pub(super) fn leave(&mut self) -> Option<Plug> {
        let plug = self.plug.take()?;
        self.let_go_of_the_link();
        self.cut();
        self.session = None;
        self.silent = false;
        self.forget_events();
        Some(plug)
    }

    /// As `leave`, by itself: the bus is told after the lock.
    pub(super) fn leave_by_itself(&mut self) {
        self.left = self.leave().map(|plug| plug.bus);
    }

    /// What was under way on the link ends, unless the phone stays in the middle of it; the session stays open on the
    /// phone.
    pub(super) fn let_go_of_the_link(&mut self) {
        if self.habits.stays_in_the_middle && self.running.is_some() {
            self.is_in_the_middle = true;
        } else {
            self.cut();
        }
        self.busy = 0;
        self.under_way = None;
        if let Some(session) = &mut self.session {
            session.last = 0;
            session.announced = None;
            session.edited.values_mut().for_each(|edited| edited.is_asked_to_end = true);
        }
    }

    /// Queues an event, when somebody claimed the phone to hear it.
    pub(super) fn tell(&mut self, code: u16, parameter: u32) {
        let silent = self.eventless || code == OBJECT_CHANGED && !self.habits.tells_changes;
        if !silent && self.plug.as_ref().is_some_and(|plug| plug.link) {
            self.events.push_back(wire::event(code, parameter));
        }
    }

    pub(super) fn tell_of_storages(&mut self) {
        let storages: Vec<u32> = self.tree.storages.iter().map(|storage| storage.id).collect();
        for storage in storages {
            self.tell(STORE_ADDED, storage);
        }
    }

    pub(super) fn has_an_event(&self) -> bool {
        !self.events_held && (!self.events.is_empty() || !self.rest_of_events.is_empty())
    }

    pub(super) fn next_event(&mut self) -> Option<Vec<u8>> {
        if self.events_held {
            return None;
        }
        if !self.habits.joins_events {
            return self.events.pop_front();
        }
        let mut joined = std::mem::take(&mut self.rest_of_events);
        joined.extend(self.events.drain(..).flatten());
        self.rest_of_events = joined.split_off(joined.len().min(EVENT_ROOM));
        (!joined.is_empty()).then_some(joined)
    }

    pub(super) fn forget_events(&mut self) {
        self.events.clear();
        self.rest_of_events.clear();
    }
}
