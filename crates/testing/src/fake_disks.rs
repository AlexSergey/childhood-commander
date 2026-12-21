//! The Mac's disks in memory, which tell their watcher when one comes or goes, and are ejected, unmounted and mounted
//! as macOS would.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use commander_core::{CancelToken, DiskError, DiskId, DiskInfo, DiskJudge, Disks, DisksWatcher, VolumeKind, ZoneAct};

use crate::gate::Gate;
use crate::lock::locked;

/// `Disks` in memory, in the order they were given. A success does to the list what macOS would and calls the watcher
/// before `act` returns: an eject takes away every volume of the `device`, an unmount sets `root` to `None`, a mount
/// gives the path it had with the next epoch. A mount of one that never had a path is `Unsupported`, an act on an id not
/// listed `Gone`, an eject or an unmount of a volume not mounted `Gone`. It acts on the startup disk and an internal one too, which
/// the real adapter refuses (`Unsupported`): that refusal is tested there.
#[derive(Default)]
pub struct FakeDisks {
    known: Mutex<Known>,
    watcher: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    /// The act that waits at the gate.
    held: Option<(ZoneAct, Arc<Gate>)>,
}

#[derive(Default)]
struct Known {
    disks: Vec<DiskInfo>,
    /// The highest epoch a disk had so far.
    last_epoch: u64,
    /// The path each disk was mounted at.
    paths: BTreeMap<DiskId, PathBuf>,
    /// The answers of the next acts, once each.
    refusals: Vec<(ZoneAct, DiskError)>,
    acts: Vec<(DiskId, ZoneAct)>,
}

impl Known {
    /// A disk of the same id is replaced in its place.
    fn put(&mut self, disk: DiskInfo) {
        self.last_epoch = self.last_epoch.max(disk.epoch);
        if let Some(root) = &disk.root {
            self.paths.insert(disk.id.clone(), root.clone());
        }
        match self.disks.iter_mut().find(|known| known.id == disk.id) {
            Some(known) => *known = disk,
            None => self.disks.push(disk),
        }
    }

    /// The act done to the list; whether it changed.
    fn act(&mut self, id: &DiskId, act: ZoneAct) -> Result<bool, DiskError> {
        let epoch = self.last_epoch + 1;
        let path = self.paths.get(id).cloned();
        let disk = self.disks.iter_mut().find(|disk| disk.id == *id).ok_or(DiskError::Gone)?;
        match act {
            ZoneAct::Eject => {
                if disk.root.is_none() {
                    return Err(DiskError::Gone);
                }
                let device = disk.device.clone();
                self.disks.retain(|disk| disk.device != device);
            }
            ZoneAct::Unmount => {
                disk.root.take().ok_or(DiskError::Gone)?;
            }
            ZoneAct::Mount if disk.root.is_some() => return Ok(false),
            ZoneAct::Mount => {
                disk.root = Some(path.ok_or(DiskError::Unsupported)?);
                disk.epoch = epoch;
                self.last_epoch = epoch;
            }
        }
        Ok(true)
    }
}

impl fmt::Debug for FakeDisks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FakeDisks").finish_non_exhaustive()
    }
}

impl FakeDisks {
    /// No disk, not even the startup disk.
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts with `disk`; the watcher is not called.
    #[must_use]
    pub fn with(self, disk: DiskInfo) -> Self {
        locked(&self.known).put(disk);
        self
    }

    /// Connects `disk` (one with the same id is replaced) and calls the watcher.
    pub fn plug(&self, disk: DiskInfo) {
        locked(&self.known).put(disk);
        self.notify();
    }

    /// Takes the disk `id` away and calls the watcher; an unknown id changes nothing and calls nothing.
    pub fn unplug(&self, id: &DiskId) {
        let removed = {
            let mut known = locked(&self.known);
            let before = known.disks.len();
            known.disks.retain(|disk| disk.id != *id);
            known.disks.len() != before
        };
        if removed {
            self.notify();
        }
    }

    /// Mounts the disk `id` anew at its path, with an epoch no disk had before, and calls the watcher; an unknown id
    /// changes nothing and calls nothing.
    pub fn remount(&self, id: &DiskId) {
        let mounted = {
            let mut known = locked(&self.known);
            let epoch = known.last_epoch + 1;
            let disk = known.disks.iter_mut().find(|disk| disk.id == *id);
            let mounted = disk.map(|disk| disk.epoch = epoch).is_some();
            if mounted {
                known.last_epoch = epoch;
            }
            mounted
        };
        if mounted {
            self.notify();
        }
    }

    /// The next `act` is answered with `error`, once; the disks stay as they are.
    #[must_use]
    pub fn refusing(self, act: ZoneAct, error: DiskError) -> Self {
        locked(&self.known).refusals.push((act, error));
        self
    }

    /// Every `act` waits at the gate, or until its token is set (`DiskError::Cancelled`).
    #[must_use]
    pub fn held(mut self, act: ZoneAct) -> (Self, Arc<Gate>) {
        let gate = Arc::new(Gate::new());
        self.held = Some((act, Arc::clone(&gate)));
        (self, gate)
    }

    /// The acts asked so far, in order, the refused ones too.
    pub fn acts(&self) -> Vec<(DiskId, ZoneAct)> {
        locked(&self.known).acts.clone()
    }

    /// Panics when a refusal was never asked for.
    #[track_caller]
    pub fn assert_kept(&self) {
        let refusals = locked(&self.known).refusals.clone();
        assert!(refusals.is_empty(), "the refusals never asked for: {refusals:?}");
    }

    /// Calls the watcher with no lock held: it may list the disks.
    fn notify(&self) {
        let watcher = locked(&self.watcher).clone();
        if let Some(watcher) = watcher {
            watcher();
        }
    }
}

impl Disks for FakeDisks {
    fn list(&self) -> Vec<DiskInfo> {
        locked(&self.known).disks.clone()
    }

    fn watch(&self, watcher: DisksWatcher) {
        let before = locked(&self.watcher).replace(Arc::from(watcher));
        drop(before);
    }

    fn act(&self, disk: &DiskId, act: ZoneAct, cancel: &CancelToken) -> Result<(), DiskError> {
        self.act_if(disk, act, cancel, &|_| Ok(()))
    }

    /// Judges the list as it is when the act is asked, under the lock the act is recorded under: a refused one is not
    /// recorded. A held act may meet another list after its gate, as a real one may.
    fn act_if(
        &self,
        disk: &DiskId,
        act: ZoneAct,
        cancel: &CancelToken,
        judge: &DiskJudge<'_>,
    ) -> Result<(), DiskError> {
        let refusal = {
            let mut known = locked(&self.known);
            judge(&known.disks)?;
            known.acts.push((disk.clone(), act));
            let refused = known.refusals.iter().position(|(refused, _)| *refused == act);
            refused.map(|at| known.refusals.remove(at).1)
        };
        if let Some(error) = refusal {
            return Err(error);
        }
        if let Some((_, gate)) = self.held.as_ref().filter(|(held, _)| *held == act)
            && !gate.wait_or_cancel(cancel)
        {
            return Err(DiskError::Cancelled);
        }
        let changed = locked(&self.known).act(disk, act)?;
        if changed {
            self.notify();
        }
        Ok(())
    }
}

/// An ordinary volume mounted at `root`: its id and device from `label`, epoch 1, writable, not the startup disk.
pub fn disk(root: &Path, label: &str, kind: VolumeKind) -> DiskInfo {
    DiskInfo {
        id: DiskId::new(label),
        device: label.to_owned(),
        label: label.to_owned(),
        kind,
        root: Some(root.to_path_buf()),
        epoch: 1,
        read_only: false,
        startup: false,
        uuid: None,
    }
}

/// The disk the system starts from, mounted at `root`: internal, writable, epoch 1.
pub fn startup_volume(root: &Path, label: &str) -> DiskInfo {
    DiskInfo { startup: true, ..disk(root, label, VolumeKind::Internal) }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;

    use commander_core::{DiskId, DiskInfo, Disks, VolumeKind};

    use super::{FakeDisks, disk, startup_volume};

    fn stick() -> DiskInfo {
        disk(Path::new("/fake/stick"), "STICK", VolumeKind::Removable)
    }

    fn counting(disks: &FakeDisks) -> Arc<AtomicUsize> {
        let calls = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&calls);
        disks.watch(Box::new(move || {
            seen.fetch_add(1, Ordering::SeqCst);
        }));
        calls
    }

    mod negative {
        use commander_core::{CancelToken, DiskError, ZoneAct};

        use super::*;

        #[test]
        fn unplugging_an_unknown_disk_calls_no_watcher() {
            let disks = FakeDisks::new().with(stick());
            let calls = counting(&disks);

            disks.unplug(&DiskId::new("OTHER"));
            disks.remount(&DiskId::new("OTHER"));

            assert_eq!(disks.list(), [stick()]);
            assert_eq!(calls.load(Ordering::SeqCst), 0);
        }

        #[test]
        fn a_refusal_changes_nothing() {
            let disks = FakeDisks::new().with(stick()).refusing(ZoneAct::Eject, DiskError::InUse { program: None });
            let calls = counting(&disks);

            let answer = disks.act(&stick().id, ZoneAct::Eject, &CancelToken::new());

            assert_eq!(answer, Err(DiskError::InUse { program: None }));
            assert_eq!(disks.list(), [stick()]);
            assert_eq!(calls.load(Ordering::SeqCst), 0);
            assert_eq!(disks.acts(), [(stick().id, ZoneAct::Eject)]);
            disks.assert_kept();
            assert_eq!(disks.act(&stick().id, ZoneAct::Eject, &CancelToken::new()), Ok(()), "once");
        }

        #[test]
        #[should_panic(expected = "never asked")]
        fn a_refusal_never_asked_for_is_not_kept() {
            let disks = FakeDisks::new().with(stick()).refusing(ZoneAct::Mount, DiskError::Gone);
            let _ = disks.act(&stick().id, ZoneAct::Unmount, &CancelToken::new());

            disks.assert_kept();
        }

        #[test]
        fn a_held_act_hears_its_token() {
            let (disks, gate) = FakeDisks::new().with(stick()).held(ZoneAct::Unmount);
            let disks = Arc::new(disks);
            let cancel = CancelToken::new();
            let (acting, token) = (Arc::clone(&disks), cancel.clone());
            let act = thread::spawn(move || acting.act(&stick().id, ZoneAct::Unmount, &token));
            assert!(gate.wait_until_reached());

            cancel.cancel();

            assert_eq!(act.join().unwrap(), Err(DiskError::Cancelled));
            assert_eq!(disks.list(), [stick()]);
        }

        #[test]
        fn what_was_never_mounted_or_listed_is_not_acted_on() {
            let never = DiskInfo { root: None, ..disk(Path::new("/fake/card"), "CARD", VolumeKind::Removable) };
            let disks = FakeDisks::new().with(never.clone());

            assert_eq!(disks.act(&never.id, ZoneAct::Mount, &CancelToken::new()), Err(DiskError::Unsupported));
            assert_eq!(disks.act(&stick().id, ZoneAct::Eject, &CancelToken::new()), Err(DiskError::Gone));
            assert_eq!(disks.list(), [never]);
        }
    }

    mod positive {
        use commander_core::{CancelToken, ZoneAct};

        use super::*;

        #[test]
        fn an_eject_takes_every_volume_of_the_device() {
            let second = DiskInfo { id: DiskId::new("STICK2"), ..stick() };
            let card = disk(Path::new("/fake/card"), "CARD", VolumeKind::Removable);
            let disks = FakeDisks::new().with(stick()).with(second).with(card.clone());
            let calls = counting(&disks);

            assert_eq!(disks.act(&stick().id, ZoneAct::Eject, &CancelToken::new()), Ok(()));

            assert_eq!(disks.list(), [card]);
            assert_eq!(calls.load(Ordering::SeqCst), 1);
        }

        #[test]
        fn an_unmount_and_a_mount_keep_the_path_and_change_the_epoch() {
            let card = DiskInfo { epoch: 5, ..disk(Path::new("/fake/card"), "CARD", VolumeKind::Removable) };
            let disks = FakeDisks::new().with(stick()).with(card.clone());
            let calls = counting(&disks);

            assert_eq!(disks.act(&stick().id, ZoneAct::Unmount, &CancelToken::new()), Ok(()));
            assert_eq!(disks.list(), [DiskInfo { root: None, ..stick() }, card.clone()]);
            assert_eq!(disks.act(&stick().id, ZoneAct::Mount, &CancelToken::new()), Ok(()));

            assert_eq!(disks.list(), [DiskInfo { epoch: 6, ..stick() }, card]);
            assert_eq!(calls.load(Ordering::SeqCst), 2);
            assert_eq!(disks.acts(), [(stick().id, ZoneAct::Unmount), (stick().id, ZoneAct::Mount)]);
        }

        #[test]
        fn a_remount_keeps_the_path_and_changes_the_epoch() {
            let card = DiskInfo { epoch: 5, ..disk(Path::new("/fake/card"), "CARD", VolumeKind::Removable) };
            let disks = FakeDisks::new().with(stick()).with(card.clone());
            let calls = counting(&disks);

            disks.remount(&stick().id);

            assert_eq!(disks.list(), [DiskInfo { epoch: 6, ..stick() }, card]);
            assert_eq!(calls.load(Ordering::SeqCst), 1);
        }

        #[test]
        fn a_disk_comes_is_replaced_and_goes_with_a_call_each_time() {
            let startup = startup_volume(Path::new("/fake"), "Disk");
            let disks = FakeDisks::new().with(startup.clone());
            let calls = counting(&disks);

            disks.plug(stick());
            let read_only = DiskInfo { read_only: true, ..stick() };
            disks.plug(read_only.clone());
            assert_eq!(disks.list(), [startup.clone(), read_only]);
            disks.unplug(&stick().id);

            assert_eq!(disks.list(), [startup]);
            assert_eq!(calls.load(Ordering::SeqCst), 3);
        }

        #[test]
        fn a_watcher_may_list() {
            let disks = Arc::new(FakeDisks::new());
            let seen = Arc::new(AtomicUsize::new(0));
            let (reader, count) = (Arc::downgrade(&disks), Arc::clone(&seen));
            disks.watch(Box::new(move || count.store(reader.upgrade().unwrap().list().len(), Ordering::SeqCst)));

            disks.plug(stick());

            assert_eq!(seen.load(Ordering::SeqCst), 1);
        }
    }
}
