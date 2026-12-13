//! What a phone says by itself, heard by a thread of its own.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, Weak};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use commander_core::{CancelToken, UsbEvents, UsbId};

use super::keeper::Wake;
use super::{Shared, locked};
use crate::events::{EventReader, PhoneEvent};
use crate::session::Epoch;
use crate::tree::Trees;

/// The longest wait for one event, and so for the thread's end once it is told.
const WAIT: Duration = Duration::from_secs(1);

/// The thread `commander-phone-events` of one session. Its drop ends and joins it: the events hold the interface too,
/// so a phone can only be opened again after that.
pub(super) struct Hearing {
    over: CancelToken,
    thread: Option<JoinHandle<()>>,
}

impl Hearing {
    /// A thread that cannot start leaves the phone unheard: an unplug is still told by the bus.
    pub(super) fn start(
        shared: Weak<Shared>,
        phone: UsbId,
        epoch: Epoch,
        trees: Arc<Mutex<Trees>>,
        mut events: Box<dyn UsbEvents>,
    ) -> Self {
        let over = CancelToken::new();
        let told = over.clone();
        let theirs = Arc::clone(&trees);
        let hear = move || {
            let tell = |told| wake(&shared, told);
            let heard = catch_unwind(AssertUnwindSafe(|| hear(&tell, phone, epoch, &trees, events.as_mut(), &told)));
            drop(events);
            if heard.is_err() {
                locked(&trees).set_unheard();
                wake(&shared, Wake::Unheard(phone, epoch));
            }
        };
        let thread = thread::Builder::new().name("commander-phone-events".to_owned()).spawn(hear);
        if thread.is_err() {
            locked(&theirs).set_unheard();
        }
        Self { over, thread: thread.ok() }
    }

    /// Tells it to end and does not wait for that.
    pub(super) fn tell_the_end(&self) {
        self.over.cancel();
    }
}

impl Drop for Hearing {
    fn drop(&mut self) {
        self.tell_the_end();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Asks nothing of the phone and takes the trees' lock alone. An error may mean that the phone left: only the bus knows.
fn hear(
    wake: &dyn Fn(Wake),
    phone: UsbId,
    epoch: Epoch,
    trees: &Mutex<Trees>,
    events: &mut dyn UsbEvents,
    over: &CancelToken,
) {
    let (mut heard, mut reader) = (false, EventReader::default());
    while !over.is_cancelled() {
        match events.next(WAIT) {
            Ok(None) => {}
            Ok(Some(transfer)) => {
                for event in reader.read(&transfer) {
                    match event {
                        PhoneEvent::Storages => wake(Wake::Storages(phone, epoch)),
                        // One that was added may be known all the same: listed while it was still being written.
                        PhoneEvent::Added(object) | PhoneEvent::Removed(object) | PhoneEvent::Changed(object) => {
                            locked(trees).forget(object);
                        }
                        PhoneEvent::Other => {}
                    }
                }
                if !std::mem::replace(&mut heard, true) {
                    wake(Wake::Heard(phone, epoch));
                }
            }
            Err(_) => {
                locked(trees).set_unheard();
                return wake(Wake::Unheard(phone, epoch));
            }
        }
    }
}

fn wake(shared: &Weak<Shared>, wake: Wake) {
    if let Some(shared) = shared.upgrade() {
        shared.wake(wake);
    }
}
