//! The phones plugged in now, as zones.

mod hearing;
mod hold;
mod keeper;
mod keys;
mod list;
mod opening;

use std::fmt;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use commander_core::{
    CancelToken, FolderSource, UsbBus, UsbId, ZoneFiles, ZoneInfo, ZoneKey, ZoneState, Zones, ZonesWatcher,
};

use crate::files::PhoneFiles;
use crate::folders::PhoneFolders;
use crate::host::HostRules;
use crate::session::{Epoch, Session};
use crate::tree::Trees;
use hold::Holds;
use keeper::{Keeper, Wake, pause};
use list::Listed;
pub(crate) use opening::{PhoneSource, ReadyStorage, RunStorage};

type Watcher = Arc<dyn Fn() + Send + Sync>;

/// The phones plugged into this Mac, a zone for each of their storages.
///
/// The thread `commander-phones` alone opens phones and changes the list, but for the space of a storage, which a
/// listing of its root stores. Nothing here waits for a phone, but a source's listing and the files', until they are
/// cancelled, and `close`, which the drop calls too. Hold no lock over that one that the watcher takes, as it may wait
/// for a call of the watcher to end.
pub struct PhoneZones {
    shared: Arc<Shared>,
    /// `None` once it was closed.
    running: Mutex<Option<Running>>,
}

/// The longest the drop waits for the threads, as long as the engine's shutdown waits for its own.
const CLOSING: Duration = Duration::from_secs(5);

/// The thread `commander-phones`.
struct Running {
    /// Dropped to cut short what it waits for.
    going_on: Sender<()>,
    /// Nothing is sent on it: it ends with the thread's work.
    over: Receiver<()>,
    thread: JoinHandle<()>,
}

/// What the threads of the phones share; the list's lock is the third of the crate's four.
pub(crate) struct Shared {
    bus: Arc<dyn UsbBus>,
    host: HostRules,
    listed: Mutex<Listed>,
    watcher: Mutex<Option<Watcher>>,
    wakes: Sender<Wake>,
    /// `PhoneZones` is being dropped.
    stop: CancelToken,
}

/// The open session of a phone and what its listings saw in it: the two begin and end together, so no handle is taken for
/// one of another session.
#[derive(Debug)]
pub(crate) struct Open {
    pub(crate) session: Arc<Session>,
    /// The second of the crate's four locks; the thread that hears the phone has it too.
    pub(crate) trees: Arc<Mutex<Trees>>,
    /// The last of the four.
    holds: Holds,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared {
    fn new(bus: Arc<dyn UsbBus>, host: HostRules) -> (Arc<Self>, Receiver<Wake>) {
        let (wakes, taken) = mpsc::channel();
        let (listed, watcher) = (Mutex::default(), Mutex::new(None));
        (Arc::new(Self { bus, host, listed, watcher, wakes, stop: CancelToken::new() }), taken)
    }

    /// Nobody hears it any more once the thread is over.
    fn wake(&self, wake: Wake) {
        let _ = self.wakes.send(wake);
    }

    /// Reads this phone's storages again soon, on `commander-phones`; returns at once. The storage events and
    /// `Notice::Idle` come through it.
    pub(crate) fn refresh_storages(&self, phone: UsbId, epoch: Epoch) {
        self.wake(Wake::Storages(phone, epoch));
    }

    /// Whether the bus still lists this phone; reads the bus, with no lock of ours held. What a link's `Failed` means:
    /// the phone is gone when this is `false`.
    pub(crate) fn is_there(&self, phone: UsbId) -> bool {
        self.bus.phones().iter().any(|there| there.id == phone)
    }

    /// Whether a phone that failed is still plugged in. One that leaves says so a moment before the bus does, so the bus is
    /// asked twice, a slice apart; the end of `stopping` cuts it short.
    fn stays_there(&self, phone: UsbId, stopping: &mut Receiver<()>) -> bool {
        self.is_there(phone) && {
            pause(&self.host, stopping);
            self.is_there(phone)
        }
    }

    /// Puts `listed` in the list's place, with the space that listings stored there meanwhile; calls the watcher, with no
    /// lock held, when the zones are others than before.
    fn publish(&self, listed: &mut Listed) {
        let mut published = locked(&self.listed);
        listed.take_readings(&mut published);
        let before = std::mem::replace(&mut *published, listed.clone());
        drop(published);
        if before.zones() == listed.zones() || self.stop.is_cancelled() {
            return;
        }
        let watcher = locked(&self.watcher).clone();
        if let Some(watcher) = watcher {
            // A watcher that panics ends its own call alone.
            let _ = catch_unwind(AssertUnwindSafe(|| watcher()));
        }
    }

    /// The old watcher is dropped with no lock held: it may be the last to know these zones.
    fn set_watcher(&self, watcher: Option<Watcher>) {
        let before = std::mem::replace(&mut *locked(&self.watcher), watcher);
        drop(before);
    }
}

impl PhoneZones {
    /// New for each side of a run: what one has read of the phone's names was read in its run. Asks nothing. `None` for
    /// a phone that is not ready.
    pub(crate) fn phone_files(&self, zone: &ZoneKey) -> Option<PhoneFiles> {
        let listed = locked(&self.shared.listed);
        let (phone, state) = listed.find(zone)?;
        listed.storage(zone).filter(|_| state == ZoneState::Ready)?;
        let device = listed.device(phone)?.to_owned();
        drop(listed);
        let source = PhoneSource { shared: Arc::clone(&self.shared), phone, key: zone.clone(), state };
        Some(PhoneFiles::new(source, device))
    }

    /// Starts `commander-phones`, which hears `bus` from then on; returns at once, with no phone yet. When the thread
    /// cannot start there are never any phones.
    pub fn new(bus: Arc<dyn UsbBus>, host: HostRules) -> Self {
        let (shared, wakes) = Shared::new(bus, host);
        let (going_on, stopping) = mpsc::channel();
        let (ends, over) = mpsc::channel::<()>();
        let keeper = Keeper::new(Arc::clone(&shared), stopping, RandomState::new().build_hasher().finish());
        let work = move || {
            keeper.run(&wakes);
            drop(wakes);
            drop(ends);
        };
        let thread = thread::Builder::new().name("commander-phones".to_owned()).spawn(work);
        let running = thread.ok().map(|thread| Running { going_on, over, thread });
        Self { shared, running: Mutex::new(running) }
    }

    /// Ends it: what is under way is stopped, every session closed with a goodbye to its phone, the threads joined. A
    /// phone that hangs is waited for no longer than `limit`; its thread ends by itself then, or with the process. The
    /// watcher is not called any more. The second time does nothing.
    pub fn close(&self, limit: Duration) {
        self.shared.stop.cancel();
        let Some(Running { going_on, over, thread }) = locked(&self.running).take() else { return };
        drop(going_on);
        self.shared.set_watcher(None);
        self.shared.wake(Wake::Stop);
        // Dropped by the watcher, on the thread itself: it ends after the call.
        if thread.thread().id() != thread::current().id()
            && over.recv_timeout(limit) == Err(RecvTimeoutError::Disconnected)
        {
            let _ = thread.join();
        }
    }
}

impl fmt::Debug for PhoneZones {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let phones = locked(&self.shared.listed).len();
        formatter.debug_struct("PhoneZones").field("phones", &phones).finish_non_exhaustive()
    }
}

impl Drop for PhoneZones {
    fn drop(&mut self) {
        self.close(CLOSING);
    }
}

impl Zones for PhoneZones {
    fn list(&self) -> Vec<ZoneInfo> {
        locked(&self.shared.listed).zones()
    }

    fn source(&self, zone: &ZoneKey) -> Option<Arc<dyn FolderSource>> {
        let (phone, state) = locked(&self.shared.listed).find(zone)?;
        let source = PhoneSource { shared: Arc::clone(&self.shared), phone, key: zone.clone(), state };
        Some(if state == ZoneState::Ready { Arc::new(PhoneFolders { source }) } else { Arc::new(source) })
    }

    fn files(&self, zone: &ZoneKey) -> Option<Arc<dyn ZoneFiles>> {
        self.phone_files(zone).map(|files| Arc::new(files) as Arc<dyn ZoneFiles>)
    }

    fn watch(&self, watcher: ZonesWatcher) {
        self.shared.set_watcher(Some(Arc::from(watcher)));
    }
}
