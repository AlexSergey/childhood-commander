mod acts;
mod runs;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use commander_core::{
    CancelToken, Entry, FolderSource, SourceError, UsbBus, UsbError, UsbEvents, UsbId, UsbLink, UsbPhone, ZoneInfo,
    ZoneState, Zones,
};
use commander_testing::{FakePhone, FakeUsbBus, Fault, Node, PhoneOperation as Op};

use super::{Keeper, Wake, taken};
use crate::datasets::{Access, StorageInfo};
use crate::error::MtpError;
use crate::files::PhoneFiles;
use crate::folders::{PUT_OFF, PhoneFolders};
use crate::host::testing::rules;
use crate::session::{Session, SessionEnd};
use crate::zones::{PhoneSource, PhoneZones, Shared};

/// A guard against a hang, never a timing assumption.
const GUARD: Duration = Duration::from_secs(10);
const STORAGE: u32 = 0x0001_0001;

type Halves = (Box<dyn UsbLink>, Box<dyn UsbEvents>);

/// What a bus answers to one opening in place of the phone.
#[derive(Clone, Copy)]
enum Opening {
    Phone,
    Busy,
    Gone,
    Failed,
    TimedOut,
    Panics,
}

/// The fake's bus, but for its openings and its looks.
#[derive(Default)]
struct ScriptedBus {
    bus: FakeUsbBus,
    /// What the next openings do; `Phone` after them.
    openings: Mutex<VecDeque<Opening>>,
    /// How many looks still find these phones, whatever left.
    stale: Mutex<(usize, Vec<UsbPhone>)>,
    /// How many times it was asked to look again.
    looks: AtomicUsize,
    /// Cancelled at the next opening that is `Busy`.
    stopped_when_busy: Mutex<Option<CancelToken>>,
    /// It cannot be watched.
    unwatched: bool,
}

impl UsbBus for ScriptedBus {
    fn phones(&self) -> Vec<UsbPhone> {
        let mut stale = self.stale.lock().unwrap();
        if stale.0 == 0 {
            return self.bus.phones();
        }
        stale.0 -= 1;
        stale.1.clone()
    }

    fn watch(&self, changed: Box<dyn Fn() + Send + Sync>) {
        if self.unwatched {
            std::panic::resume_unwind(Box::new("on purpose"));
        }
        self.bus.watch(changed);
    }

    fn look_again(&self) {
        self.looks.fetch_add(1, Ordering::SeqCst);
    }

    fn open(&self, phone: UsbId) -> Result<Halves, UsbError> {
        let next = self.openings.lock().unwrap().pop_front();
        match next.unwrap_or(Opening::Phone) {
            Opening::Phone => self.bus.open(phone),
            Opening::Busy => {
                if let Some(stop) = self.stopped_when_busy.lock().unwrap().take() {
                    stop.cancel();
                }
                Err(UsbError::Busy)
            }
            Opening::Gone => Err(UsbError::Gone),
            Opening::Failed => Err(UsbError::Failed),
            Opening::TimedOut => Err(UsbError::TimedOut),
            Opening::Panics => std::panic::resume_unwind(Box::new("on purpose")),
        }
    }
}

/// A keeper without its thread: the test hears the wakes one after another.
struct Kept {
    keeper: Keeper,
    wakes: Receiver<Wake>,
    bus: Arc<ScriptedBus>,
    /// Every list after a wake, the same one once.
    seen: Vec<Vec<ZoneInfo>>,
    _going_on: Sender<()>,
}

impl Kept {
    fn new() -> Self {
        let bus = Arc::new(ScriptedBus::default());
        let (shared, wakes) = Shared::new(Arc::<ScriptedBus>::clone(&bus), rules());
        let (going_on, stopping) = mpsc::channel();
        Self { keeper: Keeper::new(shared, stopping, 5), wakes, bus, seen: Vec::new(), _going_on: going_on }
    }

    /// With `phone` plugged in and ready.
    fn with(phone: &FakePhone) -> Self {
        let mut kept = Self::new();
        kept.bus.bus.plug(phone);
        kept.hear(Wake::Bus);
        assert_eq!(kept.states(), [ZoneState::Ready]);
        kept
    }

    fn hear(&mut self, wake: Wake) {
        self.hear_all(vec![wake]);
    }

    fn hear_all(&mut self, wakes: Vec<Wake>) {
        self.keeper.hear(wakes);
        let list = self.list();
        if self.seen.last() != Some(&list) {
            self.seen.push(list);
        }
    }

    /// Hears what comes until a list is as `wanted` says.
    fn until(&mut self, wanted: impl Fn(&Self) -> bool) {
        while !wanted(self) {
            let wake = self.wakes.recv_timeout(GUARD).expect("it never came to that");
            self.hear(wake);
        }
    }

    /// Hears what comes until a listing waits for another session.
    fn until_renewal(&mut self) {
        self.until(|kept| !kept.keeper.renewals.is_empty());
    }

    /// Counts the calls of the watcher from here.
    fn counted(&self) -> Arc<AtomicUsize> {
        let calls = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&calls);
        self.keeper.shared.set_watcher(Some(Arc::new(move || {
            counted.fetch_add(1, Ordering::SeqCst);
        })));
        calls
    }

    fn list(&self) -> Vec<ZoneInfo> {
        crate::zones::locked(&self.keeper.shared.listed).zones()
    }

    fn states(&self) -> Vec<ZoneState> {
        self.list().iter().map(|zone| zone.state).collect()
    }

    fn keys(&self) -> Vec<String> {
        self.list().iter().map(|zone| zone.key.as_str().to_owned()).collect()
    }

    /// The bus's id of the one phone there.
    fn id(&self) -> UsbId {
        self.bus.bus.phones()[0].id
    }

    /// The phone's one storage, as a panel that opens it now gets it.
    fn folders(&self) -> PhoneFolders {
        let (shared, key) = (Arc::clone(&self.keeper.shared), self.list()[0].key.clone());
        PhoneFolders { source: PhoneSource { shared, phone: self.id(), key, state: ZoneState::Ready } }
    }

    /// The files of the phone's one storage, for a run of its own.
    fn files(&self) -> PhoneFiles {
        PhoneFiles::new(self.folders().source, "the phone".to_owned())
    }

    fn session(&self) -> Arc<Session> {
        self.keeper.session(self.id()).unwrap()
    }

    fn never(&self, state: ZoneState) -> bool {
        self.seen.iter().flatten().all(|zone| zone.state != state)
    }

    /// Ends every session and its threads, then asks the phone whether all was kept.
    #[track_caller]
    fn end(self, phone: &FakePhone) {
        self.keeper.end();
        phone.assert_kept();
    }
}

/// The names `folder` lists.
fn names(folders: &PhoneFolders, folder: &str) -> Vec<String> {
    let mut entries: Vec<Entry> = Vec::new();
    folders.list(folder.as_ref(), &CancelToken::new(), &mut entries).unwrap();
    entries.into_iter().map(|entry| entry.name).collect()
}

/// Three files in `a`, one in `b`, both folders known; the phone's calls forgotten.
fn two_folders() -> (FakePhone, Kept) {
    let nodes = [Node::File("a/1", 1), Node::File("a/2", 1), Node::File("a/3", 1), Node::File("b/4", 1)];
    let phone = FakePhone::new("One").with_storage("Internal", 100, 200, &nodes);
    let kept = Kept::with(&phone);
    assert_eq!(names(&kept.folders(), "/"), ["a", "b"]);
    phone.forget_calls();
    (phone, kept)
}

/// A listing on a thread of its own, and whether it is over.
struct Listing {
    thread: JoinHandle<Result<Vec<String>, SourceError>>,
    over: Arc<AtomicBool>,
}

impl Listing {
    /// Lists `folder` as another panel does; its end sends the keeper one more wake.
    fn start(kept: &Kept, folder: &'static str) -> Self {
        let (folders, over) = (kept.folders(), Arc::new(AtomicBool::new(false)));
        let told = Arc::clone(&over);
        let thread = std::thread::spawn(move || {
            let mut entries: Vec<Entry> = Vec::new();
            let answer = folders.list(folder.as_ref(), &CancelToken::new(), &mut entries);
            told.store(true, Ordering::SeqCst);
            folders.source.shared.wake(Wake::Bus);
            answer.map(|()| entries.into_iter().map(|entry| entry.name).collect())
        });
        Self { thread, over }
    }

    /// Hears what comes until it is over.
    fn answer(self, kept: &mut Kept) -> Result<Vec<String>, SourceError> {
        kept.until(|_| self.over.load(Ordering::SeqCst));
        self.thread.join().unwrap()
    }
}

/// The events fail and the keeper heard so.
fn fail_the_events(kept: &mut Kept, phone: &FakePhone) {
    let unheard = Wake::Unheard(kept.id(), kept.session().epoch());
    phone.fail_events();
    loop {
        let wake = kept.wakes.recv_timeout(GUARD).expect("nobody heard the events fail");
        let last = wake == unheard;
        kept.hear(wake);
        if last {
            break;
        }
    }
}

/// How often `operation` came, with its first parameters.
fn asked(phone: &FakePhone, operation: Op) -> Vec<u32> {
    phone.calls().iter().filter(|call| call.operation == operation).map(|call| call.parameters[0]).collect()
}

/// What is free on the first storage of `zones`.
fn free(zones: &[ZoneInfo]) -> u64 {
    zones[0].space.unwrap().free.get()
}

fn phone() -> FakePhone {
    FakePhone::new("One").with_storage("Internal", 100, 200, &[Node::File("a.jpg", 3)])
}

/// Ends the session as `Stuck`: the phone does not come back from a cancel.
fn get_stuck(kept: &Kept, phone: &FakePhone) {
    let (session, token) = (kept.session(), CancelToken::new());
    phone.fail(Fault::NoCancel);
    phone.cancel_at(Op::GetObjectHandles, 0, &token);
    assert_eq!(session.turn(&token, |turn| turn.handles(STORAGE, None)), Err(MtpError::Cancelled));
    assert_eq!(session.end(), Some(SessionEnd::Stuck));
}

mod negative {
    use super::*;

    #[test]
    fn a_listing_under_way_is_not_cut_by_a_phone_opened_anew_for_its_events() {
        let nodes = [Node::File("a/1", 1), Node::File("a/2", 1), Node::File("a/3", 1)];
        let phone = FakePhone::new("One").with_storage("Internal", 100, 200, &nodes);
        let mut kept = Kept::with(&phone);
        let (session, epoch) = (kept.session(), kept.session().epoch());
        let trees = Arc::clone(&kept.folders().source.ready(&CancelToken::new()).unwrap().open.trees);
        let gate = phone.hold_at(Op::GetObjectInfo);
        let listing = Listing::start(&kept, "/a");
        assert!(gate.wait_until_reached());
        fail_the_events(&mut kept, &phone);

        // It read the root, whose one object is `a`, and is about to ask for `a`: the turn is free, and the listing
        // waits for the trees.
        let held = trees.lock().unwrap();
        gate.open();
        session.until_free();
        kept.hear(Wake::Storages(kept.id(), epoch));
        assert_eq!((kept.session().epoch(), session.end()), (epoch, None), "nothing under way is cut");
        drop(held);

        assert_eq!(listing.answer(&mut kept), Ok(vec!["1".to_owned(), "2".to_owned(), "3".to_owned()]));
        kept.until(|kept| kept.session().epoch() != epoch);
        kept.end(&phone);
    }

    #[test]
    fn a_listing_that_comes_before_the_phone_is_opened_anew_waits_for_the_new_session() {
        let (phone, mut kept) = two_folders();
        let epoch = kept.session().epoch();
        let gate = phone.hold_at(Op::GetObjectInfo);
        let first = Listing::start(&kept, "/a");
        assert!(gate.wait_until_reached());
        fail_the_events(&mut kept, &phone);

        // One after another they would put the opening off for ever.
        let second = Listing::start(&kept, "/b");
        kept.until_renewal();
        gate.open();

        assert_eq!(second.answer(&mut kept), Ok(vec!["4".to_owned()]));
        assert_ne!(kept.session().epoch(), epoch);
        assert_eq!(first.answer(&mut kept).map(|names| names.len()), Ok(3));
        kept.end(&phone);
    }

    #[test]
    fn a_listing_of_very_many_questions_gives_way_and_begins_again_once() {
        let names: Vec<String> = (0..PUT_OFF).map(|number| format!("{number:04}")).collect();
        let nodes: Vec<Node<'_>> =
            names.iter().map(|name| Node::File(name, 1)).chain([Node::File("last/x", 1)]).collect();
        let phone = FakePhone::new("One").with_storage("Internal", 1 << 20, 1 << 21, &nodes);
        let mut kept = Kept::with(&phone);
        let (session, epoch) = (kept.session(), kept.session().epoch());
        let trees = Arc::clone(&kept.folders().source.ready(&CancelToken::new()).unwrap().open.trees);
        let gate = phone.hold_at(Op::GetObjectInfo);
        let (reached, the_last) = mpsc::channel();
        phone.when(Op::GetObjectInfo, PUT_OFF + 1, move |_| reached.send(()).unwrap());
        let listing = Listing::start(&kept, "/last");
        assert!(gate.wait_until_reached());
        fail_the_events(&mut kept, &phone);

        // The root is read to its end; before the next question the listing waits for the trees.
        let held = trees.lock().unwrap();
        gate.open();
        the_last.recv_timeout(GUARD).unwrap();
        session.until_free();
        kept.hear(Wake::Storages(kept.id(), epoch));
        assert_ne!(kept.session().epoch(), epoch, "it is waited for no longer");
        drop(held);

        assert_eq!(listing.answer(&mut kept), Ok(vec!["x".to_owned()]));
        assert_eq!(session.end(), Some(SessionEnd::Closed));
        kept.end(&phone);
    }

    #[test]
    fn a_listing_whose_session_got_stuck_in_the_other_panel_begins_again() {
        let (phone, mut kept) = two_folders();
        let epoch = kept.session().epoch();
        let gate = phone.hold_at(Op::GetObjectInfo);
        let listing = Listing::start(&kept, "/a");
        assert!(gate.wait_until_reached());
        let (session, token) = (kept.session(), CancelToken::new());
        phone.fail(Fault::NoCancel);
        phone.cancel_at(Op::GetObjectHandles, 0, &token);
        let (waiting, other) = (
            Arc::clone(&session),
            std::thread::spawn(move || session.turn(&token, |turn| turn.handles(STORAGE, None)).map(drop)),
        );
        waiting.until_waiting(1);
        gate.open();

        assert_eq!(listing.answer(&mut kept), Ok(vec!["1".to_owned(), "2".to_owned(), "3".to_owned()]));
        assert_eq!(other.join().unwrap(), Err(MtpError::Cancelled));
        assert_eq!(waiting.end(), Some(SessionEnd::Stuck));
        assert_ne!(kept.session().epoch(), epoch);
        assert_eq!(
            asked(&phone, Op::GetObjectHandles).len(),
            4,
            "the first, the stuck one, the root and the folder anew"
        );
        kept.end(&phone);
    }

    /// A listing cut by a session that got stuck in the other panel, and the phone `Silent`: the opening after that
    /// failed.
    fn listing_cut_by_a_failed_opening(kept: &mut Kept, phone: &FakePhone) -> Listing {
        let gate = phone.hold_at(Op::GetObjectInfo);
        let listing = Listing::start(kept, "/a");
        assert!(gate.wait_until_reached());
        let (session, token) = (kept.session(), CancelToken::new());
        phone.fail(Fault::NoCancel);
        phone.cancel_at(Op::GetObjectHandles, 0, &token);
        let waiting = Arc::clone(&session);
        let other = std::thread::spawn(move || session.turn(&token, |turn| turn.handles(STORAGE, None)).map(drop));
        waiting.until_waiting(1);
        gate.open();
        assert_eq!(other.join().unwrap(), Err(MtpError::Cancelled));
        kept.until(|kept| kept.states() == [ZoneState::Silent]);
        listing
    }

    #[test]
    fn a_listing_whose_phone_does_not_come_back_after_it_got_stuck_says_why() {
        let (phone, mut kept) = two_folders();
        phone.fail(Fault::Silent { operation: Op::GetDeviceInfo });
        let listing = listing_cut_by_a_failed_opening(&mut kept, &phone);

        // It ran out of time, so the bus's looks do not try it again.
        assert_eq!(listing.answer(&mut kept), Err(SourceError::Silent));
        kept.end(&phone);
    }

    #[test]
    fn a_phone_that_stalled_in_the_middle_is_opened_again_without_a_replug() {
        let phone = phone().staying_in_the_middle();
        let mut kept = Kept::with(&phone);
        phone.slow_at(Op::GetObject, 1000);
        let session = kept.session();
        let read = session.turn(&CancelToken::new(), |turn| {
            turn.read(crate::codes::Op::GetObject, &[2], &mut |_| std::ops::ControlFlow::Continue(()))
        });
        assert!(read.is_err());
        drop(session);
        kept.until(|kept| kept.states() == [ZoneState::Silent]);

        let (asker, answers) = mpsc::channel();
        kept.hear(Wake::Try(kept.id(), crate::zones::keeper::Asker(asker)));

        assert_eq!((answers.try_recv(), kept.states()), (Ok(SourceError::Answered), vec![ZoneState::Ready]));
        kept.end(&phone);
    }

    #[test]
    fn a_listing_waits_for_the_looks_of_the_bus_before_it_says_silent() {
        let (phone, mut kept) = two_folders();
        kept.bus.openings.lock().unwrap().extend([Opening::Failed; 5]);
        let listing = listing_cut_by_a_failed_opening(&mut kept, &phone);
        kept.until_renewal();

        for left in (0..4).rev() {
            assert_eq!(kept.keeper.renewals.len(), 1, "{} looks may still bring the phone back", left + 1);
            kept.hear(Wake::Bus);
        }

        assert_eq!(listing.answer(&mut kept), Err(SourceError::Silent));
        assert_eq!(kept.states(), [ZoneState::Silent]);
        kept.end(&phone);
    }

    #[test]
    fn a_listing_begins_again_when_a_look_of_the_bus_brings_the_phone_back() {
        let (phone, mut kept) = two_folders();
        kept.bus.openings.lock().unwrap().extend([Opening::Failed; 2]);
        let listing = listing_cut_by_a_failed_opening(&mut kept, &phone);
        kept.until_renewal();

        kept.hear(Wake::Bus);
        assert_eq!(kept.states(), [ZoneState::Silent]);
        kept.hear(Wake::Bus);

        assert_eq!(listing.answer(&mut kept), Ok(vec!["1".to_owned(), "2".to_owned(), "3".to_owned()]));
        kept.end(&phone);
    }

    #[test]
    fn a_phone_that_goes_on_unheard_is_read_anew_at_every_listing() {
        let (phone, mut kept) = two_folders();
        let epoch = kept.session().epoch();
        fail_the_events(&mut kept, &phone);
        kept.until(|kept| kept.session().epoch() != epoch);
        fail_the_events(&mut kept, &phone);
        assert_eq!(names(&kept.folders(), "/b"), ["4"]);

        phone.rename_on_phone("Internal/b/4", "5");

        assert_eq!(names(&kept.folders(), "/b"), ["5"], "no event will ever say so");
        kept.end(&phone);
    }

    #[test]
    fn a_session_opened_anew_knows_no_handle_though_the_zones_stay_the_same() {
        let phone = phone();
        let mut kept = Kept::with(&phone);
        let (folders, epoch, calls) = (kept.folders(), kept.session().epoch(), kept.counted());
        assert_eq!(names(&folders, "/"), ["a.jpg"]);

        get_stuck(&kept, &phone);
        kept.until(|kept| kept.keeper.session(kept.id()).is_some_and(|session| session.epoch() != epoch));
        phone.forget_calls();

        assert_eq!(names(&folders, "/"), ["a.jpg"], "the panel's own source goes on in the new session");
        assert_eq!(asked(&phone, Op::GetObjectInfo), [1], "and knows nothing of the old one");
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        drop(folders);
        kept.end(&phone);
    }

    #[test]
    fn a_replug_heard_as_one_wake_leaves_no_handle_behind() {
        let phone = FakePhone::new("One").with_storage("Internal", 100, 200, &[Node::File("x/a.jpg", 3)]);
        let mut kept = Kept::with(&phone);
        assert_eq!(names(&kept.folders(), "/x"), ["a.jpg"]);
        let calls = kept.counted();

        kept.bus.bus.replug(&phone);
        kept.hear(Wake::Bus);
        phone.forget_calls();

        assert_eq!(calls.load(Ordering::SeqCst), 0, "the zones are the same");
        assert_eq!(names(&kept.folders(), "/x"), ["a.jpg"]);
        assert_eq!(asked(&phone, Op::GetObjectInfo), [2, 3], "every handle moved on by one");
        kept.end(&phone);
    }

    #[test]
    fn the_space_a_listing_read_outlives_the_next_change_of_the_list() {
        let phone = phone();
        let mut kept = Kept::with(&phone);
        let calls = kept.counted();
        phone.add_on_phone("Internal", Node::File("b.jpg", 40));
        assert_eq!(names(&kept.folders(), "/"), ["a.jpg", "b.jpg"]);
        assert_eq!(free(&kept.list()), 60);

        // The phone refuses to say it again: what the listing read is what is last known.
        phone.fail(Fault::Refuse { operation: Op::GetStorageInfo, code: 0x2002 });
        kept.hear(Wake::Storages(kept.id(), kept.session().epoch()));
        kept.hear(Wake::Bus);

        assert_eq!(free(&kept.list()), 60);
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        kept.end(&phone);
    }

    #[test]
    fn a_space_read_later_is_not_replaced_by_a_listings() {
        let phone = phone();
        let mut kept = Kept::with(&phone);
        assert_eq!(names(&kept.folders(), "/"), ["a.jpg"]);
        phone.add_on_phone("Internal", Node::File("b.jpg", 40));

        kept.hear(Wake::Storages(kept.id(), kept.session().epoch()));

        assert_eq!(free(&kept.list()), 60);
        kept.end(&phone);
    }

    #[test]
    fn a_space_of_an_old_session_is_not_taken() {
        let phone = phone();
        let mut kept = Kept::with(&phone);
        let info = StorageInfo { access: Access::ReadWrite, total: 200, free: 1, name: String::new() };
        let old = kept.folders().source.ready(&CancelToken::new()).unwrap();
        let epoch = kept.session().epoch();
        get_stuck(&kept, &phone);
        kept.until(|kept| kept.keeper.session(kept.id()).is_some_and(|session| session.epoch() != epoch));

        kept.folders().source.keep_the_space(&old, &info);
        assert_eq!(free(&kept.list()), 100);
        kept.hear(Wake::Bus);

        assert_eq!(free(&kept.list()), 100);
        drop(old);
        kept.end(&phone);
    }

    #[test]
    fn a_stuck_session_is_opened_once_more() {
        let phone = phone();
        let mut kept = Kept::with(&phone);
        let (keys, epoch) = (kept.keys(), kept.session().epoch());

        get_stuck(&kept, &phone);
        kept.until(|kept| kept.keeper.session(kept.id()).is_some_and(|session| session.epoch() != epoch));

        assert_eq!((kept.keys(), kept.states()), (keys, vec![ZoneState::Ready]));
        assert_eq!(kept.bus.bus.opened(&phone), 2, "no opening met our own claim");
        assert_eq!(kept.seen.len(), 1, "the list never changed");
        kept.end(&phone);
    }

    #[test]
    fn a_stuck_phone_that_cannot_be_opened_again_is_silent() {
        let phone = phone();
        let mut kept = Kept::with(&phone);

        get_stuck(&kept, &phone);
        phone.fail(Fault::Silent { operation: Op::GetDeviceInfo });
        kept.until(|kept| kept.states() == [ZoneState::Silent]);

        assert_eq!(kept.bus.bus.opened(&phone), 2);
        kept.end(&phone);
    }

    #[test]
    fn a_phone_keeps_the_name_it_said_when_it_says_none() {
        let phone = phone();
        let mut kept = Kept::new();
        kept.bus.bus.plug(&phone);
        let unnamed = UsbPhone { model: None, ..kept.bus.bus.phones().remove(0) };
        *kept.bus.stale.lock().unwrap() = (1, vec![unnamed]);
        kept.hear(Wake::Bus);

        get_stuck(&kept, &phone);
        phone.fail(Fault::Silent { operation: Op::GetDeviceInfo });
        kept.until(|kept| kept.states() == [ZoneState::Silent]);

        assert_eq!(kept.list()[0].name, "One", "not what the bus calls it");
        kept.end(&phone);
    }

    #[test]
    fn busy_after_our_own_claim_is_tried_again_quietly() {
        let phone = phone();
        let mut kept = Kept::with(&phone);
        let epoch = kept.session().epoch();

        get_stuck(&kept, &phone);
        kept.bus.openings.lock().unwrap().extend([Opening::Busy; 8]);
        kept.until(|kept| kept.keeper.session(kept.id()).is_some_and(|session| session.epoch() != epoch));

        assert!(kept.never(ZoneState::Busy) && kept.bus.openings.lock().unwrap().is_empty());
        kept.end(&phone);
    }

    #[test]
    fn busy_for_longer_than_two_seconds_is_another_programs() {
        let phone = phone();
        let mut kept = Kept::with(&phone);

        get_stuck(&kept, &phone);
        kept.bus.openings.lock().unwrap().extend([Opening::Busy; 20]);
        kept.until(|kept| kept.states() == [ZoneState::Busy]);

        // Once, and once after each of the eight waits of 250 ms.
        assert_eq!(kept.bus.openings.lock().unwrap().len(), 20 - 9);
        kept.end(&phone);
    }

    #[test]
    fn the_stop_ends_the_tries_of_our_own_claim() {
        let phone = phone();
        let mut kept = Kept::with(&phone);
        get_stuck(&kept, &phone);
        kept.bus.openings.lock().unwrap().extend([Opening::Busy; 8]);
        *kept.bus.stopped_when_busy.lock().unwrap() = Some(kept.keeper.shared.stop.clone());

        kept.until(|kept| kept.keeper.shared.stop.is_cancelled());

        assert_eq!(kept.bus.openings.lock().unwrap().len(), 7);
        kept.end(&phone);
    }

    #[test]
    fn a_phone_the_bus_still_lists_as_it_leaves_is_never_silent() {
        let phone = phone().leaving_as_failed();
        let mut kept = Kept::with(&phone);
        let (id, epoch) = (kept.id(), kept.session().epoch());
        let before = kept.bus.bus.phones();

        kept.bus.bus.unplug(&phone);
        assert!(
            kept.keeper.session(id).unwrap().turn(&CancelToken::new(), |turn| turn.handles(STORAGE, None)).is_err()
        );
        *kept.bus.stale.lock().unwrap() = (1, before);
        kept.hear(Wake::Ended(id, epoch, SessionEnd::Silent));

        assert_eq!(kept.states(), []);
        assert!(kept.never(ZoneState::Silent));
        kept.end(&phone);
    }

    #[test]
    fn an_old_sessions_news_change_nothing() {
        let phone = phone();
        let mut kept = Kept::with(&phone);
        let (id, old) = (kept.id(), kept.session().epoch());
        get_stuck(&kept, &phone);
        kept.until(|kept| kept.keeper.session(id).is_some_and(|session| session.epoch() != old));
        phone.forget_calls();

        for end in [SessionEnd::Gone, SessionEnd::Silent, SessionEnd::Stuck, SessionEnd::Closed] {
            kept.hear(Wake::Ended(id, old, end));
        }
        kept.hear(Wake::Storages(id, old));

        assert_eq!((kept.seen.len(), kept.bus.bus.opened(&phone)), (1, 2));
        assert_eq!(phone.calls(), [], "nothing is asked for an old session");
        kept.end(&phone);
    }

    #[test]
    fn a_session_we_closed_changes_nothing() {
        let phone = phone();
        let mut kept = Kept::with(&phone);

        kept.hear(Wake::Ended(kept.id(), kept.session().epoch(), SessionEnd::Closed));

        assert_eq!((kept.states(), kept.session().end()), (vec![ZoneState::Ready], None));
        kept.end(&phone);
    }

    #[test]
    fn a_refused_question_leaves_the_storages_as_they_were() {
        let phone = phone();
        let mut kept = Kept::with(&phone);

        phone.fail(Fault::Refuse { operation: Op::GetStorageIds, code: 0x2002 });
        kept.hear(Wake::Storages(kept.id(), kept.session().epoch()));

        assert_eq!(kept.states(), [ZoneState::Ready]);
        kept.end(&phone);
    }

    /// `Ready` phones lose no storage by a refusal of its info.
    #[test]
    fn a_refused_info_leaves_the_storages_as_they_were() {
        for refused in [1, 2] {
            let phone = phone();
            let mut kept = Kept::with(&phone);
            if refused == 2 {
                phone.put_card_in("Card", 1, 2);
                kept.until(|kept| kept.list().len() == 2);
            }
            let before = kept.list();
            for nth in 1..=refused {
                phone.fail_at(nth, Fault::Refuse { operation: Op::GetStorageInfo, code: 0x2019 });
            }

            kept.hear(Wake::Storages(kept.id(), kept.session().epoch()));

            assert_eq!(kept.list(), before, "{refused} storages");
            kept.end(&phone);
        }
    }

    #[test]
    fn a_refused_info_after_a_new_opening_leaves_the_storages_too() {
        let phone = phone();
        let mut kept = Kept::with(&phone);
        let epoch = kept.session().epoch();

        get_stuck(&kept, &phone);
        phone.fail(Fault::Refuse { operation: Op::GetStorageInfo, code: 0x2019 });
        kept.until(|kept| kept.keeper.session(kept.id()).is_some_and(|session| session.epoch() != epoch));

        assert_eq!((kept.states(), kept.seen.len()), (vec![ZoneState::Ready], 1));
        kept.end(&phone);
    }

    #[test]
    fn a_refused_list_after_a_new_opening_leaves_the_storages_too() {
        let phone = phone();
        let mut kept = Kept::with(&phone);
        let epoch = kept.session().epoch();

        get_stuck(&kept, &phone);
        phone.fail(Fault::Refuse { operation: Op::GetStorageIds, code: 0x2002 });
        kept.until(|kept| kept.keeper.session(kept.id()).is_some_and(|session| session.epoch() != epoch));

        assert_eq!((kept.states(), kept.seen.len()), (vec![ZoneState::Ready], 1));
        kept.end(&phone);
    }

    #[test]
    fn a_storage_that_left_goes_while_another_is_refused() {
        let phone = phone();
        let mut kept = Kept::with(&phone);
        phone.put_card_in("Card", 1, 2);
        kept.until(|kept| kept.list().len() == 2);
        let before = kept.list();

        phone.fail(Fault::Refuse { operation: Op::GetStorageInfo, code: 0x2019 });
        phone.take_card_out("Card");
        kept.until(|kept| kept.list().len() == 1);

        assert_eq!(kept.list(), before[..1]);
        kept.end(&phone);
    }

    #[test]
    fn a_phone_that_does_not_change_calls_no_watcher() {
        let phone = phone();
        let mut kept = Kept::with(&phone);
        let calls = kept.counted();
        phone.forget_calls();

        kept.hear(Wake::Storages(kept.id(), kept.session().epoch()));
        kept.hear(Wake::Bus);

        assert_eq!(phone.calls().len(), 2, "it was asked");
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        kept.end(&phone);
    }

    #[test]
    fn a_phone_whose_events_fail_is_opened_once_more() {
        let phone = phone();
        let mut kept = Kept::with(&phone);
        let (id, keys, epoch) = (kept.id(), kept.keys(), kept.session().epoch());

        phone.fail_events();
        kept.until(|kept| kept.keeper.session(id).is_some_and(|session| session.epoch() != epoch));

        assert_eq!((kept.keys(), kept.seen.len(), kept.bus.bus.opened(&phone)), (keys, 1, 2));

        // Failing again with nothing heard between, it answers all the same: it stays, and nothing opens it by itself.
        phone.fail_events();
        let failed = Wake::Unheard(id, kept.session().epoch());
        while kept.wakes.recv_timeout(GUARD).unwrap() != failed {}
        phone.forget_calls();
        kept.hear(failed);
        kept.hear(Wake::Bus);
        assert_eq!(phone.calls().len(), 2, "it was asked for its storages");
        assert_eq!((kept.seen.len(), kept.bus.bus.opened(&phone), kept.session().end()), (1, 2, None));
        phone.put_card_in("Card", 1, 2);
        kept.hear(Wake::Storages(id, kept.session().epoch()));
        assert_eq!(kept.list().len(), 2, "who writes on it still has its storages read");
        kept.end(&phone);
    }

    #[test]
    fn a_phone_that_fails_to_answer_after_its_events_failed_twice_is_silent() {
        let phone = phone();
        let mut kept = Kept::with(&phone);
        let (id, epoch) = (kept.id(), kept.session().epoch());
        phone.fail_events();
        kept.until(|kept| kept.keeper.session(id).is_some_and(|session| session.epoch() != epoch));

        phone.fail(Fault::Silent { operation: Op::GetStorageIds });
        phone.fail_events();
        kept.until(|kept| kept.states() == [ZoneState::Silent]);

        assert_eq!(kept.bus.bus.opened(&phone), 2);
        kept.end(&phone);
    }

    #[test]
    fn a_phone_heard_again_is_opened_anew_the_next_time_too() {
        let phone = phone();
        let mut kept = Kept::with(&phone);
        let id = kept.id();

        for (opened, cards) in [(2, 2), (3, 1)] {
            let epoch = kept.session().epoch();
            phone.fail_events();
            kept.until(|kept| kept.keeper.session(id).is_some_and(|session| session.epoch() != epoch));
            assert_eq!(kept.bus.bus.opened(&phone), opened);
            if cards == 2 {
                phone.put_card_in("Card", 1, 2);
            } else {
                phone.take_card_out("Card");
            }
            kept.until(|kept| kept.list().len() == cards);
        }

        kept.end(&phone);
    }

    #[test]
    fn what_is_done_by_itself_at_one_plug_comes_to_an_end() {
        let phone = phone();
        let mut kept = Kept::with(&phone);

        for _ in 0..40 {
            kept.hear(Wake::Ended(kept.id(), kept.session().epoch(), SessionEnd::Gone));
            kept.hear(Wake::Bus);
            assert_eq!(kept.states(), [ZoneState::Ready]);
        }

        assert_eq!(kept.bus.looks.load(Ordering::SeqCst), 16);
        kept.end(&phone);
    }

    #[test]
    fn an_opening_that_fails_at_once_is_tried_again_by_the_looks_alone() {
        let phone = phone();
        let mut kept = Kept::new();
        kept.bus.openings.lock().unwrap().extend([Opening::Failed; 20]);
        kept.bus.bus.plug(&phone);

        for _ in 0..8 {
            kept.hear(Wake::Bus);
            assert_eq!(kept.states(), [ZoneState::Silent]);
        }

        assert_eq!(kept.bus.openings.lock().unwrap().len(), 20 - 5, "once, and once for each of the four looks");
        assert_eq!(kept.bus.looks.load(Ordering::SeqCst), 1);
        kept.end(&phone);
    }

    #[test]
    fn an_opening_that_ran_out_of_time_is_not_tried_again() {
        let phone = phone();
        let mut kept = Kept::new();
        kept.bus.openings.lock().unwrap().push_back(Opening::TimedOut);
        kept.bus.bus.plug(&phone);

        kept.hear(Wake::Bus);
        kept.hear(Wake::Bus);

        assert_eq!(kept.states(), [ZoneState::Silent]);
        assert_eq!((kept.bus.bus.opened(&phone), kept.bus.looks.load(Ordering::SeqCst)), (0, 0));
        kept.end(&phone);
    }

    #[test]
    fn a_phone_whose_events_fail_in_a_turn_is_opened_after_it() {
        let phone = phone();
        let mut kept = Kept::with(&phone);
        let (id, session) = (kept.id(), kept.session());
        let epoch = session.epoch();
        let gate = phone.hold_at(Op::GetObjectHandles);
        let holder = std::thread::spawn(move || {
            session.turn(&CancelToken::new(), |turn| turn.handles(STORAGE, None)).map(|handles| handles.len())
        });
        assert!(gate.wait_until_reached());

        phone.fail_events();
        assert_eq!(kept.wakes.recv_timeout(GUARD), Ok(Wake::Unheard(id, epoch)));
        kept.hear(Wake::Unheard(id, epoch));
        assert_eq!((kept.session().epoch(), kept.session().end()), (epoch, None), "nothing under way is cut");
        gate.open();

        assert_eq!(holder.join().unwrap(), Ok(1));
        kept.until(|kept| kept.session().epoch() != epoch);
        kept.end(&phone);
    }

    #[test]
    fn a_phone_gone_while_the_bus_lists_it_is_looked_for_once_each_time() {
        let phone = phone();
        let mut kept = Kept::new();
        kept.bus.openings.lock().unwrap().extend([Opening::Gone; 3]);
        kept.bus.bus.plug(&phone);

        for _ in 0..3 {
            kept.hear(Wake::Bus);
            assert_eq!(kept.states(), []);
            // More for each opening would never come to an end.
            assert_eq!(kept.bus.looks.load(Ordering::SeqCst), 1);
        }
        kept.hear(Wake::Bus);

        assert_eq!(kept.states(), [ZoneState::Ready]);
        kept.hear(Wake::Ended(kept.id(), kept.session().epoch(), SessionEnd::Gone));
        assert_eq!((kept.states(), kept.bus.looks.load(Ordering::SeqCst)), (vec![], 2), "another time");
        kept.end(&phone);
    }

    #[test]
    fn the_stop_is_seen_between_two_wakes() {
        let (one, two) = (phone(), FakePhone::new("Two").with_storage("Internal", 1, 2, &[]));
        let mut kept = Kept::with(&one);
        kept.bus.bus.plug(&two);
        kept.hear(Wake::Bus);
        let wake = |kept: &Kept, place: usize, end: Option<SessionEnd>| {
            let known = &kept.keeper.phones[place];
            let (id, epoch) = (known.usb.id, known.live.as_ref().unwrap().open.session.epoch());
            end.map_or(Wake::Storages(id, epoch), |end| Wake::Ended(id, epoch, end))
        };
        let stop = kept.keeper.shared.stop.clone();
        one.when(Op::GetStorageIds, 1, move |_| stop.cancel());

        kept.hear_all(vec![wake(&kept, 0, None), wake(&kept, 1, Some(SessionEnd::Gone))]);

        assert_eq!(kept.keeper.phones.len(), 2, "the second wake was heard");
        kept.end(&one);
        two.assert_kept();
    }

    #[test]
    fn a_bus_that_cannot_be_watched_still_shows_the_phones_of_the_start() {
        let phone = phone();
        let bus = ScriptedBus { bus: FakeUsbBus::new().with(&phone), unwatched: true, ..ScriptedBus::default() };
        let zones = PhoneZones::new(Arc::new(bus), rules());
        let (call, calls) = mpsc::channel();
        zones.watch(Box::new(move || call.send(()).unwrap()));

        if zones.list().is_empty() {
            calls.recv_timeout(GUARD).unwrap();
        }

        assert_eq!(zones.list().len(), 1);
        drop(zones);
        phone.assert_kept();
    }

    #[test]
    fn a_panic_in_a_wake_does_not_end_the_thread() {
        let (phone, next) = (phone(), FakePhone::new("Two").with_storage("Internal", 1, 2, &[]));
        let mut kept = Kept::new();
        kept.bus.openings.lock().unwrap().push_back(Opening::Panics);
        kept.bus.bus.plug(&phone);
        let calls = Arc::new(Mutex::new(0));
        let counted = Arc::clone(&calls);
        kept.keeper.shared.set_watcher(Some(Arc::new(move || {
            *counted.lock().unwrap() += 1;
            std::panic::resume_unwind(Box::new("on purpose"));
        })));

        kept.hear(Wake::Bus);
        assert_eq!(kept.states(), [ZoneState::Silent], "the phone it was about");
        kept.bus.bus.plug(&next);
        kept.hear(Wake::Bus);

        assert_eq!(kept.states(), [ZoneState::Silent, ZoneState::Ready]);
        assert_eq!(*calls.lock().unwrap(), 2);
        next.assert_kept();
        kept.end(&phone);
        next.assert_kept();
    }

    #[test]
    fn a_storage_event_in_the_middle_of_a_turn_waits_for_its_end() {
        let phone = phone();
        let mut kept = Kept::with(&phone);
        let (id, session) = (kept.id(), kept.session());
        let gate = phone.hold_at(Op::GetObjectHandles);
        let holder = std::thread::spawn(move || {
            session.turn(&CancelToken::new(), |turn| turn.handles(STORAGE, None)).map(|handles| handles.len())
        });
        assert!(gate.wait_until_reached());

        phone.put_card_in("Card", 1, 2);
        assert_eq!(kept.wakes.recv_timeout(GUARD), Ok(Wake::Storages(id, kept.session().epoch())));
        kept.hear(Wake::Storages(id, kept.session().epoch()));
        assert_eq!(kept.list().len(), 1, "the list is read meanwhile, as it was");
        gate.open();

        assert_eq!(holder.join().unwrap(), Ok(1));
        kept.until(|kept| kept.list().len() == 2);
        kept.end(&phone);
    }
}

mod positive {
    use commander_core::SourceError;

    use super::super::Asker;
    use super::*;

    #[test]
    fn another_listing_gets_its_turn_between_objects() {
        let (phone, mut kept) = two_folders();
        let gate = phone.hold_at(Op::GetObjectInfo);
        let long = Listing::start(&kept, "/a");
        assert!(gate.wait_until_reached());
        let short = Listing::start(&kept, "/b");
        kept.session().until_waiting(1);
        gate.open();

        assert_eq!(long.answer(&mut kept).map(|names| names.len()), Ok(3));
        assert_eq!(short.answer(&mut kept), Ok(vec!["4".to_owned()]));

        let (handles, info) = (Op::GetObjectHandles, Op::GetObjectInfo);
        let calls: Vec<(Op, u32)> = phone
            .calls()
            .iter()
            .filter(|call| [handles, info].contains(&call.operation))
            .map(|call| (call.operation, call.parameters[if call.operation == handles { 2 } else { 0 }]))
            .collect();
        // Who comes fourth is the threads' luck.
        assert_eq!(calls[..3], [(handles, 1), (info, 2), (handles, 5)], "it came between two objects of the first");
        let mut infos = asked(&phone, info);
        infos.sort_unstable();
        assert_eq!(infos, [2, 3, 4, 6]);
        kept.end(&phone);
    }

    #[test]
    fn two_opens_share_one_attempt() {
        let phone = phone().locked();
        let mut kept = Kept::new();
        kept.bus.bus.plug(&phone);
        kept.hear(Wake::Bus);
        phone.forget_calls();
        let (asker, answers) = mpsc::channel();
        let ask = || Wake::Try(kept.id(), Asker(asker.clone()));
        let wakes = vec![ask(), ask()];

        kept.hear_all(wakes);

        assert_eq!(answers.try_iter().collect::<Vec<_>>(), [SourceError::Locked; 2]);
        assert_eq!(phone.calls().len(), 1);
        kept.end(&phone);
    }

    #[test]
    fn an_open_by_the_user_lets_the_looks_try_again() {
        let phone = phone();
        let mut kept = Kept::new();
        kept.bus.openings.lock().unwrap().extend([Opening::Failed; 6]);
        kept.bus.bus.plug(&phone);
        for _ in 0..6 {
            kept.hear(Wake::Bus);
        }
        assert_eq!((kept.states(), kept.bus.looks.load(Ordering::SeqCst)), (vec![ZoneState::Silent], 1));
        let (asker, answers) = mpsc::channel();

        kept.hear(Wake::Try(kept.id(), Asker(asker)));
        assert_eq!(answers.try_recv(), Ok(SourceError::Silent));
        kept.hear(Wake::Bus);

        assert_eq!((kept.states(), kept.bus.looks.load(Ordering::SeqCst)), (vec![ZoneState::Ready], 2));
        kept.end(&phone);
    }

    #[test]
    fn a_phone_opened_too_early_is_ready_at_a_later_look() {
        let phone = phone();
        let mut kept = Kept::new();
        kept.bus.openings.lock().unwrap().extend([Opening::Failed; 2]);
        kept.bus.bus.plug(&phone);

        for _ in 0..3 {
            kept.hear(Wake::Bus);
        }

        assert_eq!(kept.states(), [ZoneState::Ready]);
        assert_eq!(kept.bus.looks.load(Ordering::SeqCst), 1);
        kept.end(&phone);
    }

    #[test]
    fn equal_wakes_are_heard_once() {
        let (send, wakes) = mpsc::channel();
        for wake in [Wake::Bus, Wake::Stop, Wake::Bus] {
            send.send(wake).unwrap();
        }

        assert_eq!(taken(Wake::Bus, &wakes), [Wake::Bus, Wake::Stop]);
    }

    #[test]
    fn a_phone_that_shows_something_else_is_opened_anew() {
        let phone = phone();
        let mut kept = Kept::with(&phone);
        let epoch = kept.session().epoch();
        let charging = UsbPhone { shows: commander_core::PhoneInterface::Debugging, ..kept.bus.bus.phones().remove(0) };

        *kept.bus.stale.lock().unwrap() = (1, vec![charging]);
        kept.hear(Wake::Bus);
        assert_eq!(kept.states(), [ZoneState::Charging]);
        kept.hear(Wake::Bus);

        assert_eq!(kept.states(), [ZoneState::Ready]);
        assert_ne!(kept.session().epoch(), epoch);
        assert_eq!(kept.bus.bus.opened(&phone), 2, "the first claim was let go before");
        kept.end(&phone);
    }
}
