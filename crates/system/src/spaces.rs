//! The space of the volumes, read beside their list: a disk that does not answer holds nobody but its own thread.

use std::collections::BTreeMap;
use std::mem;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::thread;

use commander_core::{Space, SpaceProbe, ZoneKey, ZonesWatcher};

/// The name of every thread that reads a space.
const THREAD_NAME: &str = "commander-space";

/// The last space of each volume, read on threads of its own, at most one a mount. Nobody waits for an answer, so there
/// is no limit on it: the last space stays until another comes, however late.
pub(crate) struct Spaces {
    probe: Arc<dyn SpaceProbe>,
    known: Mutex<BTreeMap<ZoneKey, Known>>,
    told: Told,
}

/// One mount, told from another at its path by the epoch.
struct Known {
    epoch: u64,
    root: PathBuf,
    /// The last one that could be read.
    space: Option<Space>,
    /// A thread reads it now.
    under_way: bool,
    /// It was asked for during that reading: it is read once more after it.
    again: bool,
}

/// A volume as the list has it.
pub(crate) struct Mounted<'a> {
    pub(crate) key: ZoneKey,
    pub(crate) epoch: u64,
    pub(crate) root: &'a Path,
}

impl Spaces {
    /// No volume yet; `told` is called when the space of one changed.
    pub(crate) fn new(probe: Arc<dyn SpaceProbe>, told: Told) -> Arc<Self> {
        Arc::new(Self { probe, known: Mutex::default(), told })
    }

    /// The last space of each of `mounted`, in order. One not seen before has none yet and its reading begins; one that
    /// is not among them, or has another epoch, is forgotten. Of two with one key the first is the key's. A volume seen
    /// before is never read for this, so a watcher that lists the zones makes no endless turn. For one thread at a time, as the
    /// engine lists the zones: an older list that came after a newer one would forget a mount.
    pub(crate) fn of(self: &Arc<Self>, mounted: &[Mounted<'_>]) -> Vec<Option<Space>> {
        let mut begun = Vec::new();
        let mut known = self.known();
        let mut before = mem::take(&mut *known);
        for mount in mounted {
            known.entry(mount.key.clone()).or_insert_with(|| {
                let same = before.remove(&mount.key).filter(|known| known.epoch == mount.epoch);
                same.unwrap_or_else(|| {
                    begun.push(self.reading(&mount.key, mount.epoch, mount.root));
                    Known {
                        epoch: mount.epoch,
                        root: mount.root.to_path_buf(),
                        space: None,
                        under_way: true,
                        again: false,
                    }
                })
            });
        }
        let spaces = mounted.iter().map(|mount| known.get(&mount.key)?.space).collect();
        drop(known);
        for reading in begun {
            reading.start();
        }
        spaces
    }

    /// Reads it again; when a reading is under way, once more after it. Nothing for a zone that is not listed.
    pub(crate) fn look_again(self: &Arc<Self>, zone: &ZoneKey) {
        let mut guard = self.known();
        let Some(known) = guard.get_mut(zone) else { return };
        if known.under_way {
            known.again = true;
            return;
        }
        known.under_way = true;
        let reading = self.reading(zone, known.epoch, &known.root);
        drop(guard);
        reading.start();
    }

    fn reading(self: &Arc<Self>, key: &ZoneKey, epoch: u64, root: &Path) -> Reading {
        Reading {
            spaces: Arc::downgrade(self),
            probe: Arc::clone(&self.probe),
            key: key.clone(),
            epoch,
            root: root.to_path_buf(),
            is_over: false,
        }
    }

    /// Takes the answer of `reading`, unless its mount is not the one listed now: whether the space changed. The reading
    /// is over, under the same lock, when nobody asked during it.
    fn take(&self, reading: &mut Reading, space: Option<Space>) -> bool {
        let mut guard = self.known();
        let Some(known) = guard.get_mut(&reading.key).filter(|known| known.epoch == reading.epoch) else {
            reading.is_over = true;
            return false;
        };
        known.under_way = mem::take(&mut known.again);
        reading.is_over = !known.under_way;
        // One that could not be read keeps the last.
        let changed = space.is_some() && space != known.space;
        if changed {
            known.space = space;
        }
        changed
    }

    fn known(&self) -> MutexGuard<'_, BTreeMap<ZoneKey, Known>> {
        locked(&self.known)
    }
}

/// A reading under way, owned by its thread. It holds nothing but the port and a `Weak`, as it may hang for good. Dropped
/// before it is over (the probe panicked, the thread could not start), it ends, so that the volume can be asked again.
struct Reading {
    spaces: Weak<Spaces>,
    probe: Arc<dyn SpaceProbe>,
    key: ZoneKey,
    epoch: u64,
    root: PathBuf,
    is_over: bool,
}

impl Reading {
    /// Must be called with no lock held: a thread that cannot start drops the reading here.
    fn start(self) {
        let _ = thread::Builder::new().name(THREAD_NAME.to_owned()).spawn(move || self.run());
    }

    fn run(mut self) {
        while !self.is_over {
            let space = self.probe.space(&self.root);
            let Some(spaces) = self.spaces.upgrade() else { return };
            if spaces.take(&mut self, space) {
                let told = spaces.told.clone();
                drop(spaces);
                told.tell();
            }
        }
    }
}

impl Drop for Reading {
    fn drop(&mut self) {
        if self.is_over {
            return;
        }
        let Some(spaces) = self.spaces.upgrade() else { return };
        if let Some(known) = spaces.known().get_mut(&self.key).filter(|known| known.epoch == self.epoch) {
            (known.under_way, known.again) = (false, false);
        }
    }
}

/// The watcher of the zones, shared by what may change them; called with no lock held.
#[derive(Clone, Default)]
pub(crate) struct Told(Arc<Mutex<Option<Watcher>>>);

type Watcher = Arc<dyn Fn() + Send + Sync>;

impl Told {
    /// Replaces an earlier watcher.
    pub(crate) fn set(&self, watcher: ZonesWatcher) {
        let before = locked(&self.0).replace(Arc::from(watcher));
        drop(before);
    }

    pub(crate) fn tell(&self) {
        let watcher = locked(&self.0).clone();
        if let Some(watcher) = watcher {
            watcher();
        }
    }
}

pub(crate) fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // What is known stays valid whatever thread panicked holding it.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
    use std::time::Duration;

    use commander_core::ByteSize;

    use super::*;

    const GUARD: Duration = Duration::from_secs(10);

    /// A probe whose every call is answered by the test.
    struct Probe(Sender<Asked>);

    /// A call of the probe that waits for its answer. Dropped without one, it could not read the space.
    struct Asked {
        root: PathBuf,
        answer: Sender<Answer>,
        dealt_with: Receiver<()>,
    }

    enum Answer {
        Space(Option<Space>),
        Panic,
    }

    thread_local! {
        /// Goes with the thread, or with its next call of the probe: all that its last answer led to is done then.
        static ANSWERING: RefCell<Option<Sender<()>>> = const { RefCell::new(None) };
    }

    impl SpaceProbe for Probe {
        fn space(&self, root: &Path) -> Option<Space> {
            let (answer, answers) = channel();
            let (answering, dealt_with) = channel();
            ANSWERING.set(Some(answering));
            let _ = self.0.send(Asked { root: root.to_path_buf(), answer, dealt_with });
            match answers.recv() {
                Ok(Answer::Space(space)) => space,
                Ok(Answer::Panic) => std::panic::resume_unwind(Box::new("a probe that breaks")),
                Err(_) => None,
            }
        }
    }

    impl Asked {
        /// Answers, and waits until the thread did with it all it does.
        #[track_caller]
        fn says(self, space: Option<Space>) {
            self.ends_by(Answer::Space(space));
        }

        #[track_caller]
        fn ends_by(self, answer: Answer) {
            self.answer.send(answer).unwrap();
            assert_eq!(self.dealt_with.recv_timeout(GUARD), Err(RecvTimeoutError::Disconnected));
        }
    }

    /// The spaces, the calls of their probe, and how often their watcher was called.
    struct Setup {
        spaces: Arc<Spaces>,
        asks: Receiver<Asked>,
        told: Arc<AtomicUsize>,
    }

    impl Setup {
        fn new() -> Self {
            let (ask, asks) = channel();
            let (told, count) = (Told::default(), Arc::new(AtomicUsize::new(0)));
            let counted = Arc::clone(&count);
            told.set(Box::new(move || {
                counted.fetch_add(1, Ordering::SeqCst);
            }));
            Self { spaces: Spaces::new(Arc::new(Probe(ask)), told), asks, told: count }
        }

        /// `STICK` listed with `epoch`, its space read as `free` and told.
        fn with_space(epoch: u64, free: u64) -> Self {
            let setup = Self::new();
            setup.list(&[(STICK, epoch)]);
            setup.asked().says(space(free));
            assert_eq!((setup.list(&[(STICK, epoch)]), setup.told()), (vec![space(free)], 1));
            setup
        }

        fn list(&self, volumes: &[(&str, u64)]) -> Vec<Option<Space>> {
            list(&self.spaces, volumes)
        }

        fn look_again(&self, volume: &str) {
            self.spaces.look_again(&ZoneKey::new(volume));
        }

        /// The next call of the probe.
        #[track_caller]
        fn asked(&self) -> Asked {
            self.asks.recv_timeout(GUARD).expect("the probe is asked within the guard")
        }

        fn told(&self) -> usize {
            self.told.load(Ordering::SeqCst)
        }

        /// No reading of a listed volume is under way, and the probe has no call that was not looked at.
        #[track_caller]
        fn assert_idle(&self) {
            assert!(self.spaces.known().values().all(|known| !known.under_way && !known.again));
            assert!(self.asks.try_recv().is_err());
        }
    }

    const STICK: &str = "/Volumes/STICK";
    const CARD: &str = "/Volumes/CARD";

    #[expect(clippy::unnecessary_wraps, reason = "every use compares it with an answer, which may be none")]
    fn space(free: u64) -> Option<Space> {
        Some(Space { free: ByteSize::new(free), total: ByteSize::new(100) })
    }

    fn list(spaces: &Arc<Spaces>, volumes: &[(&str, u64)]) -> Vec<Option<Space>> {
        let mounted: Vec<_> = volumes
            .iter()
            .map(|(root, epoch)| Mounted { key: ZoneKey::new(*root), epoch: *epoch, root: Path::new(root) })
            .collect();
        spaces.of(&mounted)
    }

    mod negative {
        use super::*;

        #[test]
        fn an_answer_for_an_earlier_mount_is_dropped() {
            for is_late in [false, true] {
                let setup = Setup::with_space(1, 10);
                setup.look_again(STICK);
                let earlier = setup.asked();

                assert_eq!(setup.list(&[(STICK, 2)]), [None], "nothing of the stick pulled is the new one's");
                let now = setup.asked();

                if is_late {
                    now.says(space(20));
                    earlier.says(space(11));
                } else {
                    earlier.says(space(11));
                    assert_eq!((setup.list(&[(STICK, 2)]), setup.told()), (vec![None], 1));
                    now.says(space(20));
                }
                assert_eq!((setup.list(&[(STICK, 2)]), setup.told()), (vec![space(20)], 2));
                setup.assert_idle();
            }
        }

        #[test]
        fn the_end_of_an_earlier_mounts_reading_leaves_the_new_ones_under_way() {
            for answer in [Answer::Space(space(11)), Answer::Panic] {
                let setup = Setup::new();
                setup.list(&[(STICK, 1)]);
                let earlier = setup.asked();
                setup.list(&[(STICK, 2)]);
                let now = setup.asked();

                earlier.ends_by(answer);
                setup.look_again(STICK);

                // It waits for the reading under way instead of beginning a second.
                assert!(setup.spaces.known()[&ZoneKey::new(STICK)].again);
                now.says(space(20));
                setup.asked().says(space(21));
                assert_eq!(setup.list(&[(STICK, 2)]), [space(21)]);
                setup.assert_idle();
            }
        }

        #[test]
        fn what_is_asked_during_a_reading_is_read_after_it() {
            let setup = Setup::new();
            setup.list(&[(STICK, 1)]);
            let first = setup.asked();
            for _ in 0..3 {
                setup.look_again(STICK);
            }

            first.says(space(10));
            assert_eq!((setup.list(&[(STICK, 1)]), setup.told()), (vec![space(10)], 1));
            setup.asked().says(space(9));

            assert_eq!((setup.list(&[(STICK, 1)]), setup.told()), (vec![space(9)], 2));
            setup.assert_idle();
        }

        #[test]
        fn a_volume_that_hangs_has_one_thread() {
            let setup = Setup::new();
            setup.list(&[(STICK, 1)]);
            let hanging = setup.asked();

            for _ in 0..20 {
                setup.look_again(STICK);
                assert_eq!(setup.list(&[(STICK, 1)]), [None]);
            }

            // Every asking together is one call more, and it begins only after the first.
            let calls = 1 + setup.asks.try_iter().count();
            assert_eq!(calls, 1);
            hanging.says(None);
            setup.asked().says(None);
            setup.assert_idle();
        }

        #[test]
        fn the_space_of_one_comes_while_another_hangs() {
            let setup = Setup::new();
            let both = [(STICK, 1), (CARD, 2)];
            setup.list(&both);
            let (one, other) = (setup.asked(), setup.asked());
            let (_hanging, card) = if one.root == Path::new(STICK) { (one, other) } else { (other, one) };

            card.says(space(7));

            assert_eq!((setup.list(&both), setup.told()), (vec![None, space(7)], 1));
        }

        #[test]
        fn the_watcher_may_list_the_zones() {
            let setup = Setup::new();
            let (send, listed) = channel();
            let spaces = Arc::downgrade(&setup.spaces);
            setup.spaces.told.set(Box::new(move || {
                let spaces = spaces.upgrade().unwrap();
                send.send(list(&spaces, &[(STICK, 1)])).unwrap();
                spaces.told.set(Box::new(|| ()));
            }));
            setup.list(&[(STICK, 1)]);

            setup.asked().says(space(10));

            assert_eq!(listed.try_recv().unwrap(), [space(10)]);
        }

        #[test]
        fn the_zones_are_dropped_while_a_reading_hangs() {
            let Setup { spaces, asks, told } = Setup::new();
            list(&spaces, &[(STICK, 1)]);
            let hanging = asks.recv_timeout(GUARD).unwrap();
            let dropped = Arc::downgrade(&spaces);

            drop(spaces);

            assert!(dropped.upgrade().is_none());
            hanging.says(space(10));
            assert_eq!(told.load(Ordering::SeqCst), 0);
        }

        #[test]
        fn a_changed_space_asks_for_no_other() {
            let setup = Setup::new();
            let (spaces, told) = (Arc::downgrade(&setup.spaces), Arc::clone(&setup.told));
            setup.spaces.told.set(Box::new(move || {
                told.fetch_add(1, Ordering::SeqCst);
                list(&spaces.upgrade().unwrap(), &[(STICK, 1)]);
            }));
            setup.list(&[(STICK, 1)]);

            setup.asked().says(space(10));

            assert_eq!(setup.told(), 1);
            setup.assert_idle();
        }

        #[test]
        fn a_list_never_asks_anew_for_a_space_that_could_not_be_read() {
            let setup = Setup::new();
            setup.list(&[(STICK, 1)]);
            setup.asked().says(None);

            assert_eq!((setup.list(&[(STICK, 1)]), setup.told()), (vec![None], 0));
            setup.assert_idle();
        }

        #[test]
        fn two_mounts_of_one_key_make_no_endless_turn() {
            let setup = Setup::new();
            let both = [(STICK, 1), (STICK, 2)];
            setup.list(&both);
            setup.asked().says(space(10));

            assert_eq!(setup.list(&both), [space(10), space(10)]);
            setup.assert_idle();
        }

        #[test]
        fn a_volume_not_listed_is_neither_read_nor_kept() {
            let setup = Setup::with_space(1, 10);

            setup.list(&[]);
            setup.look_again(STICK);

            assert!(setup.spaces.known().is_empty());
            setup.assert_idle();
        }

        #[test]
        fn an_unreadable_space_keeps_the_last_one() {
            let setup = Setup::with_space(1, 10);
            setup.look_again(STICK);

            setup.asked().says(None);

            assert_eq!((setup.list(&[(STICK, 1)]), setup.told()), (vec![space(10)], 1));
        }

        #[test]
        fn a_probe_that_panics_can_be_asked_again() {
            let setup = Setup::with_space(1, 10);
            setup.look_again(STICK);
            setup.asked().ends_by(Answer::Panic);
            assert_eq!((setup.list(&[(STICK, 1)]), setup.told()), (vec![space(10)], 1));
            setup.assert_idle();

            setup.look_again(STICK);

            setup.asked().says(space(9));
            assert_eq!((setup.list(&[(STICK, 1)]), setup.told()), (vec![space(9)], 2));
        }

        #[test]
        fn the_same_space_is_not_told() {
            let setup = Setup::with_space(1, 10);
            setup.look_again(STICK);

            setup.asked().says(space(10));

            assert_eq!(setup.told(), 1);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_first_list_begins_the_reading() {
            let setup = Setup::new();

            assert_eq!(setup.list(&[(STICK, 1)]), [None]);

            assert_eq!(setup.asked().root, Path::new(STICK));
        }

        #[test]
        fn a_changed_space_is_told_and_listed() {
            let setup = Setup::with_space(1, 10);
            setup.look_again(STICK);

            setup.asked().says(space(9));

            assert_eq!((setup.list(&[(STICK, 1)]), setup.told()), (vec![space(9)], 2));
            setup.assert_idle();
        }
    }
}
