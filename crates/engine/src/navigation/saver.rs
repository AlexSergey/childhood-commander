//! `commander-session`: the thread that writes the session kept between launches, the latest one alone, off the
//! engine's lock.

use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

use commander_core::{KeptSession, NavigationStore};

/// The name of the saver's thread.
const THREAD_NAME: &str = "commander-session";

/// The latest session to write, the one written last, and whether the saver is closed.
#[derive(Clone)]
pub(crate) struct SessionSaver(Arc<(Mutex<Slot>, Condvar)>);

#[derive(Default)]
struct Slot {
    /// The session put last and not taken by the thread yet.
    waiting: Option<KeptSession>,
    /// The session the store took last; a failed write leaves it as it was.
    written: Option<KeptSession>,
    closed: bool,
}

impl SessionSaver {
    /// Replaces the session waiting to be written; returns at once, never writes.
    pub(crate) fn put(&self, session: KeptSession) {
        let mut slot = self.slot();
        if slot.closed {
            return;
        }
        slot.waiting = Some(session);
        drop(slot);
        self.0.1.notify_one();
    }

    /// The session waiting is written, then the thread ends; nothing put after it is written.
    pub(crate) fn close(&self) {
        self.slot().closed = true;
        self.0.1.notify_one();
    }

    /// Waits for a session to write that is not the one written last and takes it; `None` once closed with none
    /// waiting.
    fn next(&self) -> Option<KeptSession> {
        let mut slot = self.slot();
        loop {
            slot = self
                .0
                .1
                .wait_while(slot, |slot| slot.waiting.is_none() && !slot.closed)
                .unwrap_or_else(PoisonError::into_inner);
            let session = slot.waiting.take()?;
            if slot.written.as_ref() != Some(&session) {
                return Some(session);
            }
        }
    }

    /// The store took `session`: an equal one is not written again.
    fn written(&self, session: KeptSession) {
        self.slot().written = Some(session);
    }

    fn slot(&self) -> MutexGuard<'_, Slot> {
        // The slot holds whole values only: it stays valid whatever thread panicked holding it.
        self.0.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Starts `commander-session` over `store`: waits for a session, writes it unless it equals the one written last,
/// again; a failed write is silent and forgets nothing (the next session is written whole). Its end is told on the
/// receiver, which the shutdown waits on at most `Limits.shutdown`.
pub(crate) fn start(store: Arc<dyn NavigationStore>) -> io::Result<(SessionSaver, Receiver<()>, JoinHandle<()>)> {
    let saver = SessionSaver(Arc::new((Mutex::default(), Condvar::new())));
    let (ended, end) = channel();
    let worker = saver.clone();
    let thread = thread::Builder::new().name(THREAD_NAME.to_owned()).spawn(move || {
        // A store that panics ends the saving alone; the engine goes on, its sessions no longer written.
        let _ = catch_unwind(AssertUnwindSafe(|| {
            while let Some(session) = worker.next() {
                if store.save_session(&session).is_ok() {
                    worker.written(session);
                }
            }
        }));
        let _ = ended.send(());
    })?;
    Ok((saver, end, thread))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use commander_core::{CancelToken, Favourites, KeptFolder, KeptPanel, StoreError, ZoneKey};
    use commander_testing::Gate;

    use super::*;

    /// A store that keeps each session saved; its first save waits on the gate, and the saves numbered in `failing`
    /// (from 1) fail.
    #[derive(Default)]
    struct Blocking {
        gate: Gate,
        held: bool,
        failing: Vec<usize>,
        tries: Mutex<usize>,
        saved: Mutex<Vec<KeptSession>>,
    }

    impl Blocking {
        fn held() -> Self {
            Self { held: true, ..Self::default() }
        }

        fn failing(numbers: &[usize]) -> Self {
            Self { failing: numbers.to_vec(), ..Self::default() }
        }

        fn saved(&self) -> Vec<KeptSession> {
            self.saved.lock().unwrap().clone()
        }
    }

    impl NavigationStore for Blocking {
        fn load_session(&self) -> Result<KeptSession, StoreError> {
            Ok(KeptSession::default())
        }

        fn save_session(&self, session: &KeptSession) -> Result<(), StoreError> {
            let number = {
                let mut tries = self.tries.lock().unwrap();
                *tries += 1;
                *tries
            };
            if self.held && number == 1 {
                self.gate.wait_or_cancel(&CancelToken::new());
            }
            if self.failing.contains(&number) {
                return Err(StoreError::Io { kind: io::ErrorKind::PermissionDenied });
            }
            self.saved.lock().unwrap().push(session.clone());
            Ok(())
        }

        fn load_favourites(&self) -> Result<Favourites, StoreError> {
            Ok(Favourites::default())
        }

        fn save_favourites(&self, _: &Favourites) -> Result<(), StoreError> {
            Ok(())
        }
    }

    /// A session told apart by its left folder's path.
    fn session(path: &str) -> KeptSession {
        let folder = KeptFolder { zone: ZoneKey::new("/"), volume: None, path: PathBuf::from(path) };
        KeptSession { left: KeptPanel { folder: Some(folder), ..KeptPanel::default() }, ..KeptSession::default() }
    }

    /// Starts a saver over `store`.
    fn started(store: &Arc<Blocking>) -> (SessionSaver, Receiver<()>, JoinHandle<()>) {
        start(Arc::clone(store) as Arc<dyn NavigationStore>).unwrap()
    }

    /// Closes the saver and waits for its end.
    fn end(saver: &SessionSaver, ended: &Receiver<()>, thread: JoinHandle<()>) {
        saver.close();
        ended.recv().unwrap();
        thread.join().unwrap();
    }

    mod negative {
        use super::*;

        #[test]
        fn a_session_equal_to_the_last_written_is_not_written_again() {
            let store = Arc::new(Blocking::default());
            let (saver, ended, thread) = started(&store);
            saver.put(session("/a"));
            saver.put(session("/a"));
            end(&saver, &ended, thread);
            assert_eq!(store.saved(), [session("/a")]);

            let store = Arc::new(Blocking::held());
            let (saver, ended, thread) = started(&store);
            saver.put(session("/a"));
            assert!(store.gate.wait_until_reached());
            saver.put(session("/a"));
            store.gate.open();
            end(&saver, &ended, thread);
            assert_eq!(store.saved(), [session("/a")]);
        }

        #[test]
        fn a_failed_write_is_silent_and_the_next_is_tried() {
            let store = Arc::new(Blocking::failing(&[1]));
            let (saver, ended, thread) = started(&store);
            saver.put(session("/a"));
            saver.close();
            ended.recv().unwrap();
            thread.join().unwrap();
            assert_eq!(store.saved(), []);

            let store = Arc::new(Blocking { held: true, failing: vec![1], ..Blocking::default() });
            let (saver, ended, thread) = started(&store);
            saver.put(session("/a"));
            assert!(store.gate.wait_until_reached());
            saver.put(session("/a"));
            store.gate.open();
            end(&saver, &ended, thread);
            assert_eq!(store.saved(), [session("/a")], "the same session is tried again after a failure");
        }

        #[test]
        fn nothing_put_after_close_is_written() {
            let store = Arc::new(Blocking::default());
            let (saver, ended, thread) = started(&store);
            saver.close();
            saver.put(session("/a"));
            ended.recv().unwrap();
            thread.join().unwrap();
            assert_eq!(store.saved(), []);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_latest_session_alone_is_written() {
            let store = Arc::new(Blocking::held());
            let (saver, ended, thread) = started(&store);
            saver.put(session("/first"));
            assert!(store.gate.wait_until_reached());
            for path in ["/one", "/two", "/three"] {
                saver.put(session(path));
            }
            store.gate.open();
            end(&saver, &ended, thread);
            assert_eq!(store.saved(), [session("/first"), session("/three")]);
        }

        #[test]
        fn close_writes_the_one_waiting() {
            let store = Arc::new(Blocking::held());
            let (saver, ended, thread) = started(&store);
            saver.put(session("/first"));
            assert!(store.gate.wait_until_reached());
            saver.put(session("/last"));
            saver.close();
            store.gate.open();
            ended.recv().unwrap();
            thread.join().unwrap();
            assert_eq!(store.saved(), [session("/first"), session("/last")]);
        }
    }
}
