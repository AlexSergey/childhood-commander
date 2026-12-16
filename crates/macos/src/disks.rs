//! The Mac's disks: the mount table, kept true by `DiskArbitration`.

mod acts;
mod errors;
#[cfg(test)]
mod probe;
mod table;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use std::{fmt, io, mem};

use commander_core::{CancelToken, DiskError, DiskId, DiskInfo, DiskJudge, Disks, DisksWatcher, ZoneAct};

use crate::ffi::acts as calls;
use crate::ffi::disks::{Hear, Mount, Notice, hear_disks, mounts};
use crate::ffi::volume_name;
use acts::{Asked, LOOK, Patience, answer_of, asked};
use errors::{call_error, mount_error};
use table::{Table, is_still, shown};

/// How long a volume stays not mounted before it is listed: no tab comes and goes at a plug, nor at each volume an
/// eject unmounts on its way. The run loop of the disks waits no longer than that while one waits, and no shorter after
/// a mount table it could not read.
const SETTLE: Duration = Duration::from_secs(1);

type Watcher = Arc<dyn Fn() + Send + Sync>;
/// Reads the mount table.
type Read = Box<dyn Fn() -> io::Result<Vec<Mount>> + Send + Sync>;
/// Ends what `Listen` began, from any thread.
type Stop = Box<dyn FnOnce() + Send>;
/// Takes the `Stop` before the first notice.
type Started = Box<dyn FnOnce(Stop)>;

/// The Mac's disks: the mount table, kept true by `DiskArbitration` on a thread of its own.
pub struct MacDisks {
    shared: Arc<Shared>,
    /// `None` once it was closed.
    running: Mutex<Option<Running>>,
}

/// The thread `commander-disks`.
struct Running {
    /// Says nothing; its other end goes with the thread's work.
    over: Receiver<()>,
    thread: JoinHandle<()>,
}

struct Shared {
    read: Read,
    /// Held across a look's read and its apply, so that an older read is never put in after a newer one.
    looking: Mutex<()>,
    table: Mutex<Table>,
    /// The whole disks an eject is under way of, from the call to the act's end: none of their volumes is listed as not
    /// mounted meanwhile.
    ejecting: Mutex<Vec<String>>,
    watcher: Mutex<Option<Watcher>>,
    stopping: Mutex<Stopping>,
}

/// How far the end of the thread is.
enum Stopping {
    /// It may be asked for before the thread can be stopped.
    NotYet,
    Ready(Stop),
    /// Asked for, or over.
    Done,
}

impl MacDisks {
    /// Reads the mount table and starts the thread `commander-disks`; does not wait for it. An error: the table cannot
    /// be read, it has no startup disk, or no thread starts. `deaf` is called once, on that thread, when the session
    /// cannot be opened or ends by itself: the list stays as it is then, without acts and notices.
    pub fn new(deaf: impl FnOnce(io::Error) + Send + 'static) -> io::Result<MacDisks> {
        let listen =
            |started: Started, hear: &mut Hear<'_>| hear_disks(|stop| started(Box::new(move || stop.stop())), hear);
        Self::start(mounts, volume_name(Path::new("/")), SETTLE, listen, deaf)
    }

    /// `new` on any mount table and any source of notices; a volume not mounted is listed once it stayed so for
    /// `settle`.
    fn start(
        read: impl Fn() -> io::Result<Vec<Mount>> + Send + Sync + 'static,
        startup_name: Option<String>,
        settle: Duration,
        listen: impl FnOnce(Started, &mut Hear<'_>) -> io::Result<()> + Send + 'static,
        deaf: impl FnOnce(io::Error) + Send + 'static,
    ) -> io::Result<MacDisks> {
        let table = Table::of(read()?, startup_name, settle, Instant::now())
            .ok_or_else(|| io::Error::other("no mount is the startup disk"))?;
        let shared = Arc::new(Shared {
            read: Box::new(read),
            looking: Mutex::new(()),
            table: Mutex::new(table),
            ejecting: Mutex::new(Vec::new()),
            watcher: Mutex::new(None),
            stopping: Mutex::new(Stopping::NotYet),
        });
        let (ends, over) = mpsc::channel::<()>();
        let here = Arc::clone(&shared);
        let work = move || {
            here.keep(listen, deaf);
            drop(here);
            drop(ends);
        };
        let thread = thread::Builder::new().name("commander-disks".to_owned()).spawn(work)?;
        Ok(Self { shared, running: Mutex::new(Some(Running { over, thread })) })
    }

    /// Stops the thread and waits for its end, at most `limit`. Once it ended the watcher is not called any more; a
    /// call under way when the limit passed may still go on, as after a drop. A second call does nothing.
    pub fn close(&self, limit: Duration) {
        let Some(Running { over, thread }) = locked(&self.running).take() else { return };
        self.shared.set_watcher(None);
        self.shared.stop();
        // Called by the watcher, on the thread itself: it ends after the call.
        if thread.thread().id() != thread::current().id()
            && over.recv_timeout(limit) == Err(RecvTimeoutError::Disconnected)
        {
            let _ = thread.join();
        }
    }
}

impl Shared {
    /// The whole work of the thread. A notice that panics ends alone; a `listen` that does is told to `deaf`.
    fn keep(
        self: &Arc<Self>,
        listen: impl FnOnce(Started, &mut Hear<'_>) -> io::Result<()>,
        deaf: impl FnOnce(io::Error),
    ) {
        let shared = Arc::clone(self);
        let started: Started = Box::new(move |stop| shared.can_stop(stop));
        let mut hear = |notice| catch_unwind(AssertUnwindSafe(|| self.hear(notice))).unwrap_or(None);
        let ended = catch_unwind(AssertUnwindSafe(|| listen(started, &mut hear)))
            .unwrap_or_else(|_| Err(io::Error::other("the thread of the disks panicked")));
        *locked(&self.stopping) = Stopping::Done;
        if let Err(error) = ended {
            deaf(error);
        }
    }

    /// Puts the notice to a table read anew; `None`, the wait asked for passed, reads it anew alone. How long the run
    /// loop may wait before it tells again: until a volume not mounted is due; `None` without a limit. Only this look
    /// sets the wait: a volume waits only while its description, which only a notice brings, has no path, and one that
    /// a look elsewhere finds so has the notice of its mount still to come, heard here.
    fn hear(&self, notice: Option<Notice>) -> Option<Duration> {
        if let Some(notice) = notice {
            locked(&self.table).hear(notice);
        }
        self.look();
        locked(&self.table).wait(Instant::now())
    }

    /// Makes the list of the mounts read anew; calls the watcher when it differs. One look at a time reads and puts in;
    /// the table's lock is let go of before the mounts are read and before the watcher is called.
    fn look(&self) {
        let looking = locked(&self.looking);
        // A table that cannot be read leaves the list as it was.
        let Ok(mounts) = (self.read)() else {
            locked(&self.table).not_read(Instant::now());
            return;
        };
        let differs = locked(&self.table).look(mounts, Instant::now());
        drop(looking);
        if differs {
            self.tell();
        }
    }

    fn tell(&self) {
        let watcher = locked(&self.watcher).clone();
        if let Some(watcher) = watcher {
            watcher();
        }
    }

    /// The list as it is shown: the volumes of a disk under eject that are not mounted left out.
    fn shown(&self) -> Vec<DiskInfo> {
        let list = locked(&self.table).list().to_vec();
        shown(&list, &locked(&self.ejecting))
    }

    /// An eject of the whole disk `device` is under way until the guard is dropped.
    fn ejecting(&self, device: String) -> Ejecting<'_> {
        locked(&self.ejecting).push(device.clone());
        self.tell_if_not_mounted(&device);
        Ejecting { shared: self, device }
    }

    /// Calls the watcher when the list holds a volume of `device` that is not mounted: it is shown or hidden now.
    fn tell_if_not_mounted(&self, device: &str) {
        let has = locked(&self.table).list().iter().any(|disk| disk.root.is_none() && disk.device == device);
        if has {
            self.tell();
        }
    }

    /// The thread can be stopped from now on; at once, when that was asked for before.
    fn can_stop(&self, stop: Stop) {
        let mut stopping = locked(&self.stopping);
        if matches!(*stopping, Stopping::NotYet) {
            *stopping = Stopping::Ready(stop);
            return;
        }
        drop(stopping);
        stop();
    }

    fn stop(&self) {
        let before = mem::replace(&mut *locked(&self.stopping), Stopping::Done);
        if let Stopping::Ready(stop) = before {
            stop();
        }
    }

    /// The old watcher is dropped with no lock held: it may be the last to know these disks.
    fn set_watcher(&self, watcher: Option<Watcher>) {
        let before = mem::replace(&mut *locked(&self.watcher), watcher);
        drop(before);
    }
}

/// An eject of the whole disk `device` under way; its volumes not mounted are listed again when it is dropped, whatever
/// the act's end: after one that failed half way they are truly not mounted.
struct Ejecting<'a> {
    shared: &'a Shared,
    device: String,
}

impl Drop for Ejecting<'_> {
    fn drop(&mut self) {
        let mut ejecting = locked(&self.shared.ejecting);
        if let Some(at) = ejecting.iter().position(|device| *device == self.device) {
            ejecting.remove(at);
        }
        drop(ejecting);
        self.shared.tell_if_not_mounted(&self.device);
    }
}

impl fmt::Debug for MacDisks {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let disks = locked(&self.shared.table).list().len();
        formatter.debug_struct("MacDisks").field("disks", &disks).finish_non_exhaustive()
    }
}

impl Drop for MacDisks {
    /// The stop, without waiting.
    fn drop(&mut self) {
        self.shared.set_watcher(None);
        self.shared.stop();
    }
}

impl Disks for MacDisks {
    fn list(&self) -> Vec<DiskInfo> {
        self.shared.shown()
    }

    fn watch(&self, watcher: DisksWatcher) {
        self.shared.set_watcher(Some(Arc::from(watcher)));
    }

    /// From the table under its lock, held for the lookup alone.
    fn epoch_of(&self, device: u64) -> Option<u64> {
        locked(&self.shared.table).epoch_of(device)
    }

    fn act(&self, disk: &DiskId, act: ZoneAct, cancel: &CancelToken) -> Result<(), DiskError> {
        self.act_if(disk, act, cancel, &|_| Ok(()))
    }

    /// Asks macOS for what `asked` says, once `judge` let the same list through, with no lock held while it is
    /// waited for. An unmount reaches the volume only while the mount at its root is still the one listed. From the
    /// call to the end of an eject, no volume of its disk is listed as not mounted. After a success the list is made
    /// anew, and the watcher called when it differs, before this returns; a volume unmounted alone is listed as not
    /// mounted at once. A mount runs this thread's run loop while it waits; on the main thread, whose run loop is the
    /// window's, every act is `Unsupported`.
    fn act_if(
        &self,
        disk: &DiskId,
        act: ZoneAct,
        cancel: &CancelToken,
        judge: &DiskJudge<'_>,
    ) -> Result<(), DiskError> {
        if calls::on_main_thread() {
            return Err(DiskError::Unsupported);
        }
        let (asked, was, device) = {
            let table = locked(&self.shared.table);
            judge(table.list())?;
            let device = table.list().iter().find(|info| info.id == *disk).map(|info| info.device.clone());
            (asked(table.list(), disk, act)?, table.mount_of(disk).cloned(), device)
        };
        let _ejecting = device.filter(|_| act == ZoneAct::Eject).map(|device| self.shared.ejecting(device));
        let mut patience = Patience::new(cancel);
        match asked {
            Asked::Nothing => return Ok(()),
            Asked::Unmount { root, whole_disk } => {
                let now = (self.shared.read)().map_err(|error| call_error(&error))?;
                if !was.is_some_and(|was| was.root == root && is_still(&was, &now)) {
                    return Err(DiskError::Gone);
                }
                // The call names the volume by its path: a mount that replaces it between the look above and this call
                // is unmounted. The window is this short, and the list was judged just before it.
                let (answer, answers) = mpsc::channel();
                calls::unmount(&root, whole_disk, answer).map_err(|error| call_error(&error))?;
                answer_of(&answers, LOOK, &mut patience)?;
                if act == ZoneAct::Unmount {
                    locked(&self.shared.table).unmounted_here(disk);
                }
            }
            Asked::Mount { disk } => {
                let mut stopped = None;
                let mut goes_on = |slice_over: bool| {
                    let heard = if slice_over { patience.look() } else { patience.heard() };
                    heard.map_err(|error| stopped = Some(error)).is_ok()
                };
                let said = calls::mount(&disk, LOOK, &mut goes_on);
                match said.map_err(|error| call_error(&error))? {
                    Some(said) => said.map_err(mount_error)?,
                    None => return Err(stopped.unwrap_or(DiskError::NoAnswer)),
                }
            }
        }
        self.shared.look();
        Ok(())
    }
}

/// A panic while a lock was held leaves the list whole, as it is made beside and put in at the end; the mounts and the
/// descriptions under it may be newer, and the next look makes the list of them.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests;
