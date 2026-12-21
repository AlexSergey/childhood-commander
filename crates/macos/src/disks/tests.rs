use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Duration;

use commander_core::{DiskDescription, Disks};

use super::{MacDisks, Shared, locked};
use crate::ffi::disks::{Described, Hear, Mount, Notice};

/// A guard against a hang, never a timing assumption.
const GUARD: Duration = Duration::from_secs(10);

/// What the thread hears in place of the session.
enum Heard {
    Notice(Box<Notice>),
    Stop,
    /// The session ends by itself.
    End,
}

/// A `MacDisks` that hears what the test says, on a mount table the test writes.
struct Simulated {
    disks: Arc<MacDisks>,
    says: Sender<Heard>,
    mounts: Arc<Mutex<Vec<Mount>>>,
    /// The next reading of the mounts by the thread panics.
    panics: Arc<AtomicBool>,
    deaf: Receiver<String>,
}

impl MacDisks {
    fn hearing(
        mounts: &Arc<Mutex<Vec<Mount>>>,
        panics: &Arc<AtomicBool>,
        says: Sender<Heard>,
        heard: Receiver<Heard>,
        deaf: impl FnOnce(io::Error) + Send + 'static,
    ) -> Self {
        let (mounts, panics) = (Arc::clone(mounts), Arc::clone(panics));
        let read = move || {
            let mounts = locked(&mounts).clone();
            assert!(!panics.swap(false, Ordering::Relaxed), "a notice that panics");
            Ok(mounts)
        };
        let listen = move |started: super::Started, hear: &mut Hear<'_>| {
            started(Box::new(move || says.send(Heard::Stop).unwrap()));
            for word in heard {
                match word {
                    Heard::Notice(notice) => drop(hear(Some(*notice))),
                    Heard::Stop => return Ok(()),
                    Heard::End => break,
                }
            }
            Err(io::Error::other("ended"))
        };
        Self::start(read, None, Duration::ZERO, listen, deaf).unwrap()
    }
}

impl Simulated {
    fn new() -> Self {
        let mounts = Arc::new(Mutex::new(vec![mount("/", "disk3s1", libc::MNT_ROOTFS)]));
        let panics = Arc::default();
        let (says, heard) = mpsc::channel();
        let (tells, deaf) = mpsc::channel();
        let deaf_to = move |error: io::Error| tells.send(error.to_string()).unwrap();
        let disks = Arc::new(MacDisks::hearing(&mounts, &panics, says.clone(), heard, deaf_to));
        Self { disks, says, mounts, panics, deaf }
    }

    /// Mounts a volume and says so.
    fn mount(&self, name: &str) {
        let root = format!("/Volumes/{name}");
        locked(&self.mounts).push(mount(&root, name, 0));
        self.say(there(name, name, &root));
    }

    fn say(&self, notice: Notice) {
        self.says.send(Heard::Notice(Box::new(notice))).unwrap();
    }

    /// The names listed at each call of the watcher.
    fn watched(&self) -> Receiver<Vec<String>> {
        let (calls, called) = mpsc::channel();
        let disks = Arc::downgrade(&self.disks);
        self.disks.watch(Box::new(move || {
            if let Some(disks) = disks.upgrade() {
                let _ = calls.send(labels(&disks));
            }
        }));
        called
    }
}

/// A `MacDisks` on the startup disk alone that hears by `listen`, and what `deaf` is told.
fn listening(
    listen: impl FnOnce(super::Started, &mut Hear<'_>) -> io::Result<()> + Send + 'static,
) -> (MacDisks, Receiver<String>) {
    let (tells, deaf) = mpsc::channel();
    let read = || Ok(vec![mount("/", "disk3s1", libc::MNT_ROOTFS)]);
    let deaf_to = move |error: io::Error| tells.send(error.to_string()).unwrap();
    (MacDisks::start(read, None, Duration::ZERO, listen, deaf_to).unwrap(), deaf)
}

fn labels(disks: &MacDisks) -> Vec<String> {
    disks.list().into_iter().filter(|disk| !disk.startup).map(|disk| disk.label).collect()
}

fn mount(root: &str, disk: &str, flags: libc::c_int) -> Mount {
    Mount {
        root: PathBuf::from(root),
        disk: Some(disk.to_owned()),
        file_system: "apfs".to_owned(),
        device: 1,
        flags: (flags | libc::MNT_LOCAL).cast_unsigned(),
    }
}

fn there(id: &str, name: &str, root: &str) -> Notice {
    Notice::There(Described {
        id: id.to_owned(),
        whole: None,
        description: DiskDescription { label: Some(name.to_owned()), ..DiskDescription::default() },
        path: Some(PathBuf::from(root)),
        mountable: true,
        content: None,
        file_system: None,
        on_device: None,
        uuid: None,
    })
}

/// Waits until the watcher is called with `labels`, passing over the lists before; the thread reads the mounts the test
/// wrote at each notice, so a mount may be listed before the notices said before it are heard.
fn until(called: &Receiver<Vec<String>>, labels: &[&str]) {
    while called.recv_timeout(GUARD).unwrap() != labels {}
}

/// A volume of the whole disk `whole` that nobody mounted, labelled by its id.
fn unmounted(id: &str, whole: &str) -> Notice {
    let description = DiskDescription {
        label: Some(id.to_owned()),
        removable: Some(true),
        internal: Some(false),
        ..DiskDescription::default()
    };
    let described = Described {
        id: id.to_owned(),
        whole: Some(whole.to_owned()),
        description,
        path: None,
        mountable: true,
        content: None,
        file_system: Some("msdos".to_owned()),
        on_device: None,
        uuid: None,
    };
    Notice::There(described)
}

mod negative {
    use commander_core::{CancelToken, DiskError, DiskId, ZoneAct};

    use super::*;

    #[test]
    fn an_act_on_the_startup_disk_is_unsupported() {
        let simulated = Simulated::new();
        for act in [ZoneAct::Eject, ZoneAct::Unmount, ZoneAct::Mount] {
            let answer = simulated.disks.act(&DiskId::new("disk3s1"), act, &CancelToken::new());
            assert_eq!(answer, Err(DiskError::Unsupported));
        }
    }

    #[test]
    fn a_judge_that_refuses_stops_the_act_on_the_list_it_resolves() {
        let simulated = Simulated::new();
        let called = simulated.watched();
        simulated.mount("a");
        assert_eq!(called.recv_timeout(GUARD).unwrap(), ["a"]);
        let judged = Mutex::new(Vec::new());

        let answer = simulated.disks.act_if(&DiskId::new("a"), ZoneAct::Unmount, &CancelToken::new(), &|list| {
            *locked(&judged) = list.to_vec();
            Err(DiskError::Development)
        });

        assert_eq!(answer, Err(DiskError::Development));
        assert_eq!(*locked(&judged), simulated.disks.list());
    }

    #[test]
    fn a_notice_that_changes_nothing_calls_no_watcher() {
        let simulated = Simulated::new();
        let called = simulated.watched();
        simulated.mount("a");
        assert_eq!(called.recv_timeout(GUARD).unwrap(), ["a"]);
        simulated.say(Notice::Left { id: "disk9".to_owned() });
        // The barrier: heard after the one that changes nothing.
        simulated.say(there("a", "renamed", "/Volumes/a"));

        assert_eq!(called.recv_timeout(GUARD).unwrap(), ["renamed"]);
        simulated.disks.close(GUARD);
        assert!(called.try_recv().is_err());
    }

    #[test]
    fn a_second_close_does_nothing() {
        let simulated = Simulated::new();
        simulated.disks.close(GUARD);
        simulated.disks.close(GUARD);
        assert_eq!(simulated.disks.list().len(), 1);
    }

    #[test]
    fn a_session_that_cannot_open_is_told_once_and_the_list_stays() {
        let (disks, deaf) = listening(|_, _| Err(io::Error::other("not opened")));

        assert_eq!(deaf.recv_timeout(GUARD).unwrap(), "not opened");
        disks.close(GUARD);
        assert!(deaf.recv().is_err());
        assert_eq!(disks.list().len(), 1);
    }

    #[test]
    fn a_session_that_panics_is_told_once_and_the_list_stays() {
        let (disks, deaf) = listening(|_, _| unreachable!("a session that panics"));

        assert_eq!(deaf.recv_timeout(GUARD).unwrap(), "the thread of the disks panicked");
        disks.close(GUARD);
        assert!(deaf.recv().is_err());
        assert_eq!(disks.list().len(), 1);
    }

    #[test]
    fn a_session_that_ends_by_itself_is_told_once_and_the_list_stays() {
        let simulated = Simulated::new();
        simulated.says.send(Heard::End).unwrap();

        assert_eq!(simulated.deaf.recv_timeout(GUARD).unwrap(), "ended");
        simulated.disks.close(GUARD);
        assert!(simulated.deaf.recv().is_err());
        assert_eq!(simulated.disks.list().len(), 1);
    }

    #[test]
    fn a_thread_that_was_stopped_is_not_deaf() {
        let simulated = Simulated::new();
        simulated.disks.close(GUARD);
        assert!(simulated.deaf.recv().is_err());
    }

    #[test]
    fn a_notice_that_panics_ends_alone() {
        let simulated = Simulated::new();
        let called = simulated.watched();
        simulated.panics.store(true, Ordering::Relaxed);
        simulated.say(Notice::Left { id: "disk9".to_owned() });
        simulated.mount("a");

        assert_eq!(called.recv_timeout(GUARD).unwrap(), ["a"]);
        assert!(!simulated.panics.load(Ordering::Relaxed));
        simulated.disks.close(GUARD);
        assert!(simulated.deaf.recv().is_err());
    }

    #[test]
    fn a_close_before_the_thread_can_be_stopped_is_not_lost() {
        let (lets, let_go) = mpsc::channel::<()>();
        let (stops, stopped) = mpsc::channel();
        let listen = move |started: super::super::Started, _: &mut Hear<'_>| {
            let_go.recv().unwrap();
            started(Box::new(move || stops.send(()).unwrap()));
            Ok(())
        };
        let (disks, _deaf) = listening(listen);

        disks.close(Duration::ZERO);
        assert!(stopped.try_recv().is_err());
        lets.send(()).unwrap();
        stopped.recv_timeout(GUARD).unwrap();
    }

    #[test]
    fn a_volume_of_a_disk_under_eject_is_not_listed_as_not_mounted() {
        let simulated = Simulated::new();
        let called = simulated.watched();
        simulated.say(unmounted("disk4s2", "disk4"));
        assert_eq!(called.recv_timeout(GUARD).unwrap(), ["disk4s2"]);

        let ejecting = simulated.disks.shared.ejecting("disk4".to_owned());

        assert_eq!(called.recv_timeout(GUARD).unwrap(), Vec::<String>::new());
        simulated.say(unmounted("disk4s3", "disk4"));
        simulated.mount("a");
        until(&called, &["a"]);
        assert_eq!(labels(&simulated.disks), ["a"]);
        drop(ejecting);
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_watcher_is_called_after_a_change_and_may_read_the_list() {
        let simulated = Simulated::new();
        let called = simulated.watched();
        simulated.mount("a");
        assert_eq!(called.recv_timeout(GUARD).unwrap(), ["a"]);
        simulated.mount("b");
        assert_eq!(called.recv_timeout(GUARD).unwrap(), ["a", "b"]);
    }

    #[test]
    fn a_later_watcher_replaces_the_first() {
        let simulated = Simulated::new();
        let first = simulated.watched();
        let second = simulated.watched();
        simulated.mount("a");

        assert_eq!(second.recv_timeout(GUARD).unwrap(), ["a"]);
        assert!(first.recv().is_err());
    }

    #[test]
    fn the_mounts_are_read_and_put_in_by_one_look_at_a_time() {
        let shared: Arc<OnceLock<Weak<Shared>>> = Arc::default();
        let held = Arc::new(Mutex::new(Vec::new()));
        let (seen, during) = (Arc::clone(&shared), Arc::clone(&held));
        let read = move || {
            if let Some(shared) = seen.get().and_then(Weak::upgrade) {
                locked(&during).push(shared.looking.try_lock().is_err());
            }
            Ok(vec![mount("/", "disk3s1", libc::MNT_ROOTFS)])
        };
        let listen = |started: crate::disks::Started, _: &mut Hear<'_>| {
            started(Box::new(|| {}));
            Ok(())
        };
        let disks = MacDisks::start(read, None, Duration::ZERO, listen, |_| {}).unwrap();
        shared.set(Arc::downgrade(&disks.shared)).unwrap();

        disks.shared.look();

        assert_eq!(*locked(&held), [true]);
    }

    #[test]
    fn close_ends_the_thread() {
        let simulated = Simulated::new();
        let called = simulated.watched();
        simulated.disks.close(GUARD);

        assert!(simulated.says.send(Heard::Stop).is_err());
        assert!(called.recv().is_err());
    }

    #[test]
    fn after_a_failed_eject_it_is_listed() {
        let simulated = Simulated::new();
        let called = simulated.watched();
        let ejecting = simulated.disks.shared.ejecting("disk4".to_owned());
        simulated.say(unmounted("disk4s1", "disk4"));
        simulated.say(unmounted("disk5s1", "disk5"));
        simulated.mount("a");
        until(&called, &["a", "disk5s1"]);
        assert!(!labels(&simulated.disks).contains(&"disk4s1".to_owned()));

        drop(ejecting);

        until(&called, &["a", "disk4s1", "disk5s1"]);
    }

    #[test]
    fn an_unmounted_volume_is_listed_without_a_root() {
        let simulated = Simulated::new();
        let called = simulated.watched();
        simulated.mount("a");
        assert_eq!(called.recv_timeout(GUARD).unwrap(), ["a"]);

        locked(&simulated.mounts).retain(|mount| mount.root != Path::new("/Volumes/a"));
        simulated.say(unmounted("a", "a"));

        assert_eq!(called.recv_timeout(GUARD).unwrap(), ["a"]);
        let listed = simulated.disks.list();
        let card = listed.iter().find(|disk| disk.label == "a").unwrap();
        assert_eq!((card.id.as_str(), card.root.as_deref()), ("a", None));
    }
}
