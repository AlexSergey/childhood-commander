//! A phone in memory that answers the phones' file protocol (MTP) on the wire, behind the core's USB ports.
//!
//! It is as hard as the first phone was seen to be, and harder where a test asks for it: a double kinder than a real
//! phone would hide the loss of a file.

mod answers;
mod content;
mod conversation;
mod fault;
mod link;
pub(crate) mod names;
mod state;
#[cfg(test)]
mod tests;
mod tree;
mod wire;

use std::fmt;
use std::sync::{Arc, Condvar, Mutex, PoisonError, Weak};

use commander_core::{CancelToken, PhoneInterface, Timestamp, UsbError, UsbEvents, UsbId, UsbLink, UsbPhone};

use crate::fake_usb_bus::Inner as Bus;
use crate::lock::locked;
use crate::{FakeUsbBus, Gate, Node};

pub use content::phone_byte;
use fault::Cue;
pub use fault::{Ability, Fault, PhoneOperation};
use state::{
    KEEPS_PARTIAL, NO_CANCEL, OBJECT_ADDED, OBJECT_CHANGED, OBJECT_REMOVED, STORE_ADDED, STORE_REMOVED, State,
};

/// The largest file `FakePhone::content` gives; `holds` looks at any.
const WHOLE: u64 = 64 * 1024 * 1024;
/// How much of a file `holds` looks at at once.
const LOOKED_AT: u64 = 1024 * 1024;

/// One phone; cheap to clone, every clone is the same phone.
#[derive(Clone)]
pub struct FakePhone {
    shared: Arc<Shared>,
}

/// The phone behind its one lock; `changed` wakes the events.
struct Shared {
    name: String,
    state: Mutex<State>,
    changed: Condvar,
}

impl Shared {
    /// Runs `work`, wakes who waits for an event and, when the phone left by itself, tells its bus with no lock held.
    fn act<T>(&self, work: impl FnOnce(&mut State) -> T) -> T {
        let mut state = locked(&self.state);
        let done = work(&mut state);
        let left = state.left.take();
        drop(state);
        self.changed.notify_all();
        if let Some(bus) = left.as_ref().and_then(Weak::upgrade) {
            bus.tell();
        }
        done
    }
}

/// The last handle of the phone is gone: a cue that never happened is a test that proved nothing, so it fails here.
impl Drop for Shared {
    fn drop(&mut self) {
        let unused = self.state.get_mut().unwrap_or_else(PoisonError::into_inner).unused_cues();
        // A second panic would hide the first.
        assert!(
            unused.is_empty() || std::thread::panicking(),
            "the test asked the phone for what never happened (`forget_cues` when it is meant): {unused:#?}"
        );
    }
}

/// What a read, a rename and a move of an entry without its file, one `Leftover::StillListed`, are answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeftoverActs {
    /// `0x2002`, nothing changes.
    Refused,
    /// `0x2001`; a read gives no byte, a rename and a move list the entry under its new name or in its new folder, its
    /// info otherwise as before, still without a file.
    Done,
}

/// How an entry without its file is said. All stay in their folder's handles.
///
/// The first phone refused no delete of a second handle, so it is one of the first two; which, is not known.
/// The third is what Android's source may answer, never seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leftover {
    /// Its info as before, its delete answered `0x2001`, and it is listed on; the rest by `LeftoverActs`.
    StillListed,
    /// Its info and every act on it `0x2009`.
    Unknown,
    /// Its info says 0 bytes; its content, a rename and a move `0x2002`, its delete `0x2012`.
    Refused,
}

/// A command that came.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhoneCall {
    pub operation: PhoneOperation,
    pub parameters: Vec<u32>,
    pub transaction: u32,
}

/// An object of a storage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhoneObject {
    /// Its path in the storage, without the storage's name.
    pub path: String,
    pub handle: u32,
    /// `None` for a folder.
    pub size: Option<u64>,
    pub modified: Timestamp,
}

impl fmt::Debug for FakePhone {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_tuple("FakePhone").field(&self.shared.name).finish()
    }
}

/// How a test builds a phone.
impl FakePhone {
    /// Maker `Fake`, model `name`, serial `FAKE-<name>`, every ability, one interface `Files { number: 0 }`, packets of
    /// 512 bytes, no storage. It keeps dates and tells names apart by case: what the specification promises, not what
    /// the first phone did (`like_the_first`).
    pub fn new(name: &str) -> Self {
        let shared = Shared { name: name.to_owned(), state: Mutex::new(State::new(name)), changed: Condvar::new() };
        Self { shared: Arc::new(shared) }
    }

    fn built(self, change: impl FnOnce(&mut State)) -> Self {
        self.shared.act(change);
        self
    }

    /// The first storage is `0x0001_0001`, the next `0x0002_0001`. `nodes` in their order get handles from 1 on, across
    /// the storages; a missing parent folder is made first. A path may come twice: two objects of one name. `free` is
    /// what is free with the nodes there. Every node's date is 2026-01-02 03:04:05 UTC.
    #[must_use]
    pub fn with_storage(self, name: &str, free: u64, total: u64, nodes: &[Node<'_>]) -> Self {
        self.built(|state| state.tree.add_storage(name, free, total, nodes))
    }

    /// Takes an ability away: its operations are not offered, and refused.
    #[must_use]
    pub fn without(self, ability: Ability) -> Self {
        self.built(|state| {
            state.taken_away.insert(ability);
        })
    }

    /// A sent date is dropped: a new file's is 2026-06-01 00:00:00 UTC.
    #[must_use]
    pub fn dropping_dates(self) -> Self {
        self.built(|state| state.habits.keeps_dates = false)
    }

    /// Dates are said in this offset from UTC, without a zone.
    #[must_use]
    pub fn in_time_zone(self, minutes: i32) -> Self {
        self.built(|state| state.habits.zone = minutes)
    }

    /// The storage ignores case, the form of an accent, `ß` beside `ss` and the characters nobody sees (a guess but for
    /// plain case, see `names.rs`), the phone's check does not: a send, a rename or a move onto another case of a name
    /// replaces the file there, silently. Its old object stays listed under its name, and reading either gives the new
    /// bytes. A delete of one takes the file; the other is then as `with_leftover` says, `StillListed` at first. A send
    /// empties the file that is there as it starts, so a cut one costs it.
    #[must_use]
    pub fn ignoring_case(self) -> Self {
        self.built(|state| state.tree.customs.ignores_case = true)
    }

    /// How an object without its file is said, still in its folder's handles.
    #[must_use]
    pub fn with_leftover(self, leftover: Leftover) -> Self {
        self.built(|state| state.tree.customs.leftover = leftover)
    }

    /// What a `StillListed` one answers to a read, a rename and a move: `LeftoverActs::Refused` at first. The first
    /// phone did not show it.
    #[must_use]
    pub fn with_leftover_acts(self, acts: LeftoverActs) -> Self {
        self.built(|state| state.tree.customs.acts = acts)
    }

    /// What the first phone was seen to do: `dropping_dates`, `ignoring_case`, `showing_storages_late`,
    /// `leaving_as_failed`, and `0x2002` for a name with one of `" * : < > ? \ |`. Its datasets are like the recorded
    /// ones: a folder's own entry last in a property list, the date it was made said too, fixed memory.
    #[must_use]
    pub fn like_the_first(self) -> Self {
        self.dropping_dates().ignoring_case().showing_storages_late().leaving_as_failed().built(|state| {
            state.tree.customs.refuses_characters = true;
            state.habits.own_entry_last = true;
            state.habits.says_when_made = true;
            state.habits.fixed_memory = true;
        })
    }

    /// A second entry `name` in the folder of `path`, of the same file: what another case of a name leaves behind.
    #[must_use]
    pub fn with_second_entry(self, path: &str, name: &str) -> Self {
        self.add_second_entry(path, name);
        self
    }

    /// A second object of the same name as `path` (the form `storage name/path`), 7 bytes long.
    #[must_use]
    pub fn with_twin(self, path: &str) -> Self {
        self.add_twin(path);
        self
    }

    /// The file at `path` holds exactly `bytes`, not those of its `Node`; what is free changes by the difference.
    #[must_use]
    pub fn with_content(self, path: &str, bytes: &[u8]) -> Self {
        self.at(path, |state, handle| match state.tree.file_mut(handle) {
            Some(file) => file.content = Arc::new(content::Content::kept(bytes.to_vec())),
            None => state.misused(&format!("{path} is no file")),
        });
        self
    }

    /// The file at `path` holds `length` zeros, which are counted, not kept: one past 4 GiB costs no memory.
    #[must_use]
    pub fn with_zeros(self, path: &str, length: u64) -> Self {
        self.at(path, |state, handle| match state.tree.file_mut(handle) {
            Some(file) => file.content = Arc::new(content::Content::zeros(length)),
            None => state.misused(&format!("{path} is no file")),
        });
        self
    }

    /// Gives `path` the name of these UTF-16 units, whatever they are.
    #[must_use]
    pub fn with_raw_name(self, path: &str, name: &[u16]) -> Self {
        self.at(path, |state, handle| {
            if let Some(object) = state.tree.objects.get_mut(&handle) {
                object.name = name.to_vec();
            }
        });
        self
    }

    /// The 12-byte header of a data phase comes alone in a short packet.
    #[must_use]
    pub fn splitting_headers(self) -> Self {
        self.built(|state| state.habits.splits_headers = true)
    }

    /// A data phase that divides by the packet ends without its empty packet.
    #[must_use]
    pub fn without_empty_packets(self) -> Self {
        self.built(|state| state.habits.empty_packets = false)
    }

    /// Shows an MTP interface without a storage until `FakeUsbBus::unlock` or `allow_access`.
    #[must_use]
    pub fn locked(self) -> Self {
        self.built(|state| state.locked = true)
    }

    /// The first `GetStorageIDs` of each session answers none; then `StoreAdded` is queued and the storages are there.
    #[must_use]
    pub fn showing_storages_late(self) -> Self {
        self.built(|state| state.habits.storages_late = true)
    }

    /// After an unplug the first answer of its link and of its events is `Failed`, every later one `Gone`.
    #[must_use]
    pub fn leaving_as_failed(self) -> Self {
        self.built(|state| state.habits.leaves_as_failed = true)
    }

    /// To how many status requests after a cancel it says that it is busy: 1 at first, as the first phone did, which took
    /// 1.3 s for it. Nothing is left in the pipe after a cancel: that a client reads it empty is not proved here.
    #[must_use]
    pub fn busy_after_a_cancel(self, answers: u32) -> Self {
        self.built(|state| state.habits.busy_answers = answers)
    }

    /// A link that is dropped in the middle of a transaction leaves the phone there, as one that still writes: it takes
    /// no command, until a cancel request or an unplug. By the sources of such phones; not measured on one. Without this
    /// the transaction ends with its link, which is the kinder way.
    #[must_use]
    pub fn staying_in_the_middle(self) -> Self {
        self.built(|state| state.habits.stays_in_the_middle = true)
    }

    /// Asked for more than `bytes` of a file at once, it gives so many and says so, as the specification lets a phone. Not
    /// seen on the first phone.
    #[must_use]
    pub fn giving_at_most(self, bytes: u32) -> Self {
        self.built(|state| state.habits.most_of_a_part = bytes)
    }

    /// The events that wait come joined, 24 bytes at a time, as in interrupt packets of 8 bytes that each event fills: one
    /// may be cut by the end of a transfer. Not seen on the first phone.
    #[must_use]
    pub fn joining_events(self) -> Self {
        self.built(|state| state.habits.joins_events = true)
    }

    /// Shows `PhoneInterface::Debugging` alone; `open` answers `Failed`.
    #[must_use]
    pub fn charging(self) -> Self {
        self.built(|state| state.charging = true)
    }

    /// Neither offers nor sends the event of a changed object, `0x4007`.
    #[must_use]
    pub fn without_change_events(self) -> Self {
        self.built(|state| state.habits.tells_changes = false)
    }

    /// Every object's info says 0 for its storage. Not seen on the first phone.
    #[must_use]
    pub fn without_storages_in_infos(self) -> Self {
        self.built(|state| state.habits.names_storages = false)
    }

    /// The storage says that it is read only, and refuses every change with `0x200E`. What the specification says: no
    /// such storage was seen.
    #[must_use]
    pub fn with_read_only(self, storage: &str) -> Self {
        self.built(|state| {
            if !state.tree.lock_storage(storage) {
                state.misused(&format!("there is no storage {storage}"));
            }
        })
    }

    /// Another serial number, or none.
    #[must_use]
    pub fn with_serial(self, serial: Option<&str>) -> Self {
        self.built(|state| state.serial = serial.map(str::to_owned))
    }

    /// Another size of a packet.
    #[must_use]
    pub fn with_packet(self, packet: usize) -> Self {
        self.built(|state| state.packet = packet)
    }
}

/// What a test makes happen.
impl FakePhone {
    /// The fault happens at the next matching operation, once; `KeepsPartial` and `NoCancel` hold from now on.
    pub fn fail(&self, fault: Fault) {
        self.fail_at(1, fault);
    }

    /// As `fail`, at the `nth` matching operation from now (1 is the next). Of two due at once the second waits for the
    /// operation after it.
    pub fn fail_at(&self, nth: usize, fault: Fault) {
        self.shared.act(|state| match fault {
            Fault::KeepsPartial => {
                state.habits.keeps_partial = true;
                state.unused.insert(KEEPS_PARTIAL);
            }
            Fault::NoCancel => {
                state.habits.ignores_cancel = true;
                state.unused.insert(NO_CANCEL);
            }
            fault if !fault.can_happen() => state.misused(&format!("{fault:?} needs an operation with such data")),
            fault => {
                if let Some(operation) = fault.operation() {
                    state.cues.add(operation, nth, Cue::Fault(fault));
                }
            }
        });
    }

    /// The answer to the next `operation` waits for the gate; the command was taken. A gate the test has let go of, and
    /// an unplug, end the wait too.
    #[must_use = "the answer waits only while the gate is kept"]
    pub fn hold_at(&self, operation: PhoneOperation) -> Arc<Gate> {
        let gate = Arc::new(Gate::new());
        self.shared.act(|state| state.cues.add(operation, 1, Cue::Hold(Arc::downgrade(&gate))));
        gate
    }

    /// Cancels `token` when `bytes` of the next `operation`'s data have passed (0: when its command came). When fewer
    /// come, or the data is that of a refused operation, it is not cancelled and the cue never happened.
    pub fn cancel_at(&self, operation: PhoneOperation, bytes: u64, token: &CancelToken) {
        self.shared.act(|state| state.cues.add(operation, 1, Cue::Cancel(bytes, token.clone())));
    }

    /// Runs `act` once, when the command of the `nth` `operation` from now came and before the phone acts on it, with no
    /// lock held: the test may change the phone it is given, cancel a token or unplug the phone there (`bus`). An act
    /// that holds a clone of this phone or its bus keeps both alive, and an act that never ran is then not told at the
    /// end but by `unused_cues` alone.
    pub fn when(&self, operation: PhoneOperation, nth: usize, act: impl FnOnce(&Self) + Send + 'static) {
        self.shared.act(|state| state.cues.add(operation, nth, Cue::Act(Box::new(act))));
    }

    /// The next `operation` answers `TimedOut` to the first `polls` receives, then answers.
    pub fn slow_at(&self, operation: PhoneOperation, polls: u32) {
        self.shared.act(|state| state.cues.add(operation, 1, Cue::Slow(polls)));
    }

    /// From now on the info and the format of `path` say a file for a folder and a folder for a file.
    pub fn mistake_kind(&self, path: &str) {
        self.at(path, |state, handle| {
            if let Some(object) = state.tree.objects.get_mut(&handle) {
                object.mistaken = true;
            }
        });
    }

    /// As `with_second_entry`, in the middle of a run (inside `when`).
    pub fn add_second_entry(&self, path: &str, name: &str) {
        self.at(path, |state, handle| {
            if !state.tree.add_second_entry(handle, name) {
                state.misused(&format!("{path} has no file for a second entry"));
            }
        });
    }

    /// As `with_twin`, in the middle of a run (inside `when`).
    pub fn add_twin(&self, path: &str) {
        self.at(path, |state, handle| {
            state.tree.add_twin(handle);
        });
    }

    /// The folder `path` lists this number too from now on, one that can be no handle. Not seen on the first phone.
    pub fn list_a_number(&self, path: &str, number: u32) {
        self.at(path, |state, handle| state.tree.numbers.push((handle, number)));
    }

    /// After the next plug every handle keeps its number, so an old one means what has it then.
    pub fn keeping_handles(&self) {
        self.shared.act(|state| state.keeps_handles = true);
    }

    /// An app on the phone makes `node`, the missing folders above it first; the event of each is queued.
    pub fn add_on_phone(&self, storage: &str, node: Node<'_>) {
        self.shared.act(|state| {
            let Some(storage) = state.tree.storage_named(storage) else {
                return state.misused(&format!("there is no storage {storage}"));
            };
            for made in state.tree.make(storage, node) {
                state.tree.settle(made, false);
                state.tell(OBJECT_ADDED, made);
            }
        });
    }

    /// An app on the phone removes `path`, a folder with everything in it; its event is queued.
    pub fn remove_on_phone(&self, path: &str) {
        self.at(path, |state, handle| {
            state.tree.remove(handle);
            state.tell(OBJECT_REMOVED, handle);
        });
    }

    /// An app on the phone writes a file of exactly the name of `path`: its entry keeps its handle and has the app's file
    /// from now on, `size` bytes of `phone_byte` for that handle; `0x4007` is queued. A guess, the harder one: whether a
    /// real phone keeps the handle is not measured. Of an object open for editing the new size is said at once, while that
    /// of our own writes is said only once the edit ends: the fake is kinder here than a phone that says the old size of
    /// both, and no test meets that one.
    pub fn rewrite_on_phone(&self, path: &str, size: u64) {
        self.at(path, |state, handle| {
            state.tree.rewrite(handle, size);
            let edited = state.session.as_mut().and_then(|session| session.edited.get_mut(&handle));
            if let Some(edited) = edited {
                edited.size_before = size;
            }
            state.tell(OBJECT_CHANGED, handle);
        });
    }

    /// An app on the phone renames `path`; its handle stays and `0x4007` is queued. Whether a real phone keeps the
    /// handle is not measured.
    pub fn rename_on_phone(&self, path: &str, name: &str) {
        self.at(path, |state, handle| {
            state.tree.rename(handle, tree::units(name));
            state.tell(OBJECT_CHANGED, handle);
        });
    }

    /// An app on the phone moves `path` into `to`, a storage's name or a folder in one; its handle stays and `0x4007` is
    /// queued. Whether a real phone keeps the handle is not measured.
    pub fn move_on_phone(&self, path: &str, to: &str) {
        self.at(path, |state, handle| {
            let folder = state.tree.find(to);
            let storage = state.tree.storage_named(to.split('/').next().unwrap_or(to));
            let Some(storage) = storage.filter(|_| folder.is_some() || !to.contains('/')) else {
                return state.misused(&format!("there is no {to} on the phone"));
            };
            state.tree.relocate(handle, storage, folder.unwrap_or(tree::ROOT));
            state.tell(OBJECT_CHANGED, handle);
        });
    }

    /// A card `name` without a file is put in; `0x4004` is queued.
    pub fn put_card_in(&self, name: &str, free: u64, total: u64) {
        self.shared.act(|state| {
            state.tree.add_storage(name, free, total, &[]);
            if let Some(storage) = state.tree.storage_named(name) {
                state.tell(STORE_ADDED, storage);
            }
        });
    }

    /// The card `name` is taken out, with everything on it; `0x4005` is queued.
    pub fn take_card_out(&self, name: &str) {
        self.shared.act(|state| match state.tree.remove_storage(name) {
            Some(storage) => state.tell(STORE_REMOVED, storage),
            None => state.misused(&format!("there is no storage {name}")),
        });
    }

    /// While held, no event is given; then all of them, in order: an event that comes late.
    pub fn hold_events(&self, held: bool) {
        self.shared.act(|state| state.events_held = held);
    }

    /// The next wait for an event fails once, a wait under way too, and the phone stays plugged in.
    pub fn fail_events(&self) {
        self.shared.act(|state| state.events_fail = true);
    }

    /// Queues no event from now on: an event may come late or never.
    pub fn without_events(&self) {
        self.shared.act(|state| state.eventless = true);
    }

    /// Changes the object at `path`; a path that is not there is the test's mistake, said among the broken rules.
    fn at(&self, path: &str, change: impl FnOnce(&mut State, u32)) {
        self.shared.act(|state| match state.tree.find(path) {
            Some(handle) => change(state, handle),
            None => state.misused(&format!("there is no {path} on the phone")),
        });
    }
}

/// What a test reads.
impl FakePhone {
    /// Every operation whose command came, in order.
    pub fn calls(&self) -> Vec<PhoneCall> {
        locked(&self.shared.state).calls.clone()
    }

    /// Every cue that still waits, or whose operation came and that changed nothing there; empty when all of them
    /// happened. The drop of the phone's last clone asks it too and fails the test, but for a thread that panics.
    pub fn unused_cues(&self) -> Vec<String> {
        locked(&self.shared.state).unused_cues()
    }

    /// What `unused_cues` says is meant so: nothing waits any more. `KeepsPartial` and `NoCancel` hold on.
    pub fn forget_cues(&self) {
        drop(self.shared.act(State::forget_cues));
    }

    /// The bus it is plugged into.
    pub fn bus(&self) -> Option<FakeUsbBus> {
        let bus = locked(&self.shared.state).plug.as_ref()?.bus.upgrade()?;
        Some(FakeUsbBus::of(bus))
    }

    pub fn forget_calls(&self) {
        locked(&self.shared.state).calls.clear();
    }

    /// Asks all that a test must not miss: fails it when a cue never happened or changed nothing, and when a rule of the
    /// protocol was broken. Every test on the fake ends with it, in its own thread; the drop of the last clone asks for
    /// the cues alone, and may come in a thread nobody joins.
    #[track_caller]
    pub fn assert_kept(&self) {
        let (cues, rules) = (self.unused_cues(), self.broken_rules());
        assert!(
            cues.is_empty() && rules.is_empty(),
            "{:?}: what never happened (`forget_cues` when it is meant): {cues:#?}; the broken rules: {rules:#?}",
            self.shared.name
        );
    }

    /// The broken rules are what the test is about.
    pub fn forget_broken_rules(&self) {
        locked(&self.shared.state).broken_rules.clear();
    }

    /// What a client did that the protocol forbids, in order, and what a test asked for that can not be; empty for a
    /// good one.
    pub fn broken_rules(&self) -> Vec<String> {
        locked(&self.shared.state).broken_rules.clone()
    }

    /// Every object of the storage `name`: its path, its size (`None` for a folder), its date, by path then handle.
    pub fn objects(&self, storage: &str) -> Vec<PhoneObject> {
        let state = locked(&self.shared.state);
        let id = state.tree.storage_named(storage);
        let mine = state.tree.objects.iter().filter(|(_, object)| Some(object.storage) == id);
        let mut objects: Vec<PhoneObject> = mine
            .map(|(handle, object)| {
                let (size, modified) = state.tree.facts(object);
                PhoneObject { path: state.tree.path(*handle), handle: *handle, size, modified }
            })
            .collect();
        objects.sort_by(|one, other| (&one.path, one.handle).cmp(&(&other.path, other.handle)));
        objects
    }

    /// All the bytes of the first object at `path` (`storage name/path`); `None` for a folder and for an entry without its
    /// file. Only for a file up to 64 MiB, a larger one is the test's mistake: `holds` looks at any.
    pub fn content(&self, path: &str) -> Option<Vec<u8>> {
        let mut state = locked(&self.shared.state);
        let content = Arc::clone(&state.tree.file(state.tree.find(path)?)?.content);
        if content.length() > WHOLE {
            state.misused(&format!("{path} is too large for `content`"));
            return None;
        }
        drop(state);
        Some(content.read(0, WHOLE))
    }

    /// Whether the first object at `path` is a file of exactly `length` bytes, each the one `byte` says for its offset.
    /// The bytes of a file made on a phone are those of `phone_byte`.
    pub fn holds(&self, path: &str, length: u64, byte: impl Fn(u64) -> u8) -> bool {
        let state = locked(&self.shared.state);
        let file = state.tree.find(path).and_then(|handle| state.tree.file(handle));
        let Some(content) = file.map(|file| Arc::clone(&file.content)) else { return false };
        drop(state);
        let mut starts = (0..length).step_by(usize::try_from(LOOKED_AT).unwrap_or(usize::MAX));
        let same = |start: u64| (start..).zip(content.read(start, LOOKED_AT)).all(|(at, there)| there == byte(at));
        content.length() == length && starts.all(same)
    }
}

/// What the bus does with a phone.
impl FakePhone {
    /// False when it is plugged in already.
    pub(crate) fn plug_in(&self, id: u64, bus: Weak<Bus>) -> bool {
        self.shared.act(|state| {
            let free = state.plug.is_none();
            if free {
                state.arrive(id, bus);
            }
            free
        })
    }

    /// False when it is not plugged in.
    pub(crate) fn leave(&self) -> bool {
        self.shared.act(|state| state.leave().is_some())
    }

    pub(crate) fn unlock(&self) {
        self.shared.act(|state| {
            if std::mem::take(&mut state.locked) {
                if let Some(session) = &mut state.session {
                    session.storages_late = false;
                }
                state.tell_of_storages();
            }
        });
    }

    pub(crate) fn set_held(&self, held: bool) {
        self.shared.act(|state| state.held = held);
    }

    pub(crate) fn opened(&self) -> usize {
        locked(&self.shared.state).opened
    }

    /// What the system knows of it, when it is still the plug `id`.
    pub(crate) fn shown_as(&self, id: u64) -> Option<UsbPhone> {
        let state = locked(&self.shared.state);
        state.is_plugged_as(id).then(|| UsbPhone {
            id: UsbId::new(id),
            vendor: 0x1234,
            // A phone changes it with its USB mode.
            product: if state.charging { 0x5679 } else { 0x5678 },
            serial: state.serial.clone(),
            maker: Some("Fake".to_owned()),
            model: Some(state.model.clone()),
            shows: if state.charging { PhoneInterface::Debugging } else { PhoneInterface::Files { number: 0 } },
        })
    }

    #[expect(clippy::type_complexity, reason = "the two halves of one phone, as `UsbBus::open` gives them")]
    pub(crate) fn open(&self, id: u64) -> Result<(Box<dyn UsbLink>, Box<dyn UsbEvents>), UsbError> {
        self.shared.act(|state| {
            state.opened += 1;
            let (held, charging) = (state.held, state.charging);
            let plug = state.plug.as_mut().filter(|plug| plug.id == id).ok_or(UsbError::Gone)?;
            if held || plug.link || plug.events {
                return Err(UsbError::Busy);
            }
            if charging {
                return Err(UsbError::Failed);
            }
            (plug.link, plug.events) = (true, true);
            state.forget_events();
            Ok(())
        })?;
        let (link, events) = link::claim(&self.shared, id);
        Ok((Box::new(link), Box::new(events)))
    }
}
