//! The Mac's USB in memory, with the phones a test plugs in.

use std::fmt;
use std::sync::{Arc, Mutex};

use commander_core::{UsbBus, UsbError, UsbEvents, UsbId, UsbLink, UsbPhone};

use crate::FakePhone;
use crate::lock::locked;

/// The phones plugged into this Mac, in memory; implements `UsbBus`. Cheap to clone, every clone is the same bus.
#[derive(Clone, Debug, Default)]
pub struct FakeUsbBus(Arc<Inner>);

type Watcher = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
pub(crate) struct Inner {
    /// Every plug there ever was, its number one more than its place: an old id finds its phone, and that it is gone.
    plugs: Mutex<Vec<FakePhone>>,
    watcher: Mutex<Option<Watcher>>,
}

impl fmt::Debug for Inner {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Inner").field("plugs", &locked(&self.plugs)).finish_non_exhaustive()
    }
}

impl Inner {
    /// Calls the watcher, with no lock held.
    pub(crate) fn tell(&self) {
        let watcher = locked(&self.watcher).clone();
        if let Some(watcher) = watcher {
            watcher();
        }
    }
}

#[expect(clippy::unused_self, reason = "what happens to a phone at its cable is asked of the bus; the phone keeps it")]
impl FakeUsbBus {
    pub(crate) fn of(inner: Arc<Inner>) -> Self {
        Self(inner)
    }

    /// No phone.
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts with `phone` plugged in; the watcher is not called.
    #[must_use]
    pub fn with(self, phone: &FakePhone) -> Self {
        self.take_in(phone);
        self
    }

    /// Plugs it in under a new `UsbId` and calls the watcher. A phone already plugged in changes nothing. One that was
    /// plugged in before has every handle moved on by one, however it left, so an old handle means another file
    /// (`FakePhone::keeping_handles` for once not).
    pub fn plug(&self, phone: &FakePhone) {
        if self.take_in(phone) {
            self.0.tell();
        }
    }

    fn take_in(&self, phone: &FakePhone) -> bool {
        let mut plugs = locked(&self.0.plugs);
        let plugged = phone.plug_in(plugs.len() as u64 + 1, Arc::downgrade(&self.0));
        if plugged {
            plugs.push(phone.clone());
        }
        plugged
    }

    /// It is no longer in `phones()`, its link and events answer `Gone` from now on, then the watcher is called. A test
    /// may call it in mid-transfer. A phone that is not plugged in changes nothing.
    pub fn unplug(&self, phone: &FakePhone) {
        if phone.leave() {
            self.0.tell();
        }
    }

    /// `unplug`, then `plug`.
    pub fn replug(&self, phone: &FakePhone) {
        self.unplug(phone);
        self.plug(phone);
    }

    /// Shows its storages and sends `StoreAdded` (0x4004) for each; the bus changes nothing.
    pub fn unlock(&self, phone: &FakePhone) {
        phone.unlock();
    }

    /// The access to the files of a phone `locked()` is allowed and it leaves USB for it: `unplug`, then `plug` with its
    /// storages, the watcher called at each. `unlock` is the other way: the storages come in the same session.
    pub fn allow_access(&self, phone: &FakePhone) {
        self.unplug(phone);
        phone.unlock();
        self.plug(phone);
    }

    /// Another program holds the interface: `open` answers `Busy` until `let_go`. The bus changes nothing.
    pub fn hold(&self, phone: &FakePhone) {
        phone.set_held(true);
    }

    /// The other program lets go of it.
    pub fn let_go(&self, phone: &FakePhone) {
        phone.set_held(false);
    }

    /// How many times `open` was asked for this phone, refusals included.
    pub fn opened(&self, phone: &FakePhone) -> usize {
        phone.opened()
    }
}

impl UsbBus for FakeUsbBus {
    fn phones(&self) -> Vec<UsbPhone> {
        let plugs = locked(&self.0.plugs).clone();
        (1..).zip(plugs).filter_map(|(id, phone)| phone.shown_as(id)).collect()
    }

    /// Called in the thread of the plug or the unplug, with no lock held.
    fn watch(&self, changed: Box<dyn Fn() + Send + Sync>) {
        *locked(&self.0.watcher) = Some(Arc::from(changed));
    }

    /// Nothing comes late here: every change was told as it was made.
    fn look_again(&self) {}

    fn open(&self, phone: UsbId) -> Result<(Box<dyn UsbLink>, Box<dyn UsbEvents>), UsbError> {
        let place = phone.get().checked_sub(1).and_then(|place| usize::try_from(place).ok());
        let found = place.and_then(|place| locked(&self.0.plugs).get(place).cloned());
        found.ok_or(UsbError::Gone)?.open(phone.get())
    }
}
