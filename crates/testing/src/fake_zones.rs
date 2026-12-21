//! A zone list in memory that tells its watcher when it changes.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use commander_core::{
    CancelToken, DiskError, FolderSource, Space, VolumeInfo, ZoneAct, ZoneFiles, ZoneInfo, ZoneKey, ZoneKind,
    ZoneState, Zones, ZonesWatcher,
};

use crate::gate::Gate;
use crate::lock::locked;

/// A zone list in memory; implements `Zones`. `add`, `add_not_mounted`, `remove` and `set_state` call the watcher. A
/// successful act does to the list what macOS would and calls the watcher before it returns: an eject takes away every
/// zone of the volume's `device`, an unmount puts the zone's `not_mounted` one in its place, a mount of that one puts
/// the volume back with the next epoch, another zone; a mount of one that is mounted changes nothing. An act on a key
/// not listed, or listed with another epoch than the one asked about, is `Gone`. A zone not mounted has no source.
#[derive(Default)]
pub struct FakeZones {
    zones: Mutex<Vec<(ZoneInfo, Arc<dyn FolderSource>)>>,
    /// The volume each zone not mounted is when it is mounted, by the key of the zone not mounted.
    mounted: Mutex<BTreeMap<ZoneKey, ZoneInfo>>,
    files: Mutex<BTreeMap<ZoneKey, Arc<dyn ZoneFiles>>>,
    looks: Mutex<Vec<ZoneKey>>,
    watcher: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    acts: Mutex<Acts>,
}

/// The acts asked, their refusals and the gate they wait at.
#[derive(Default)]
struct Acts {
    asked: Vec<(ZoneKey, ZoneAct)>,
    refusals: BTreeMap<ZoneKey, DiskError>,
    held: Option<Arc<Gate>>,
}

impl fmt::Debug for FakeZones {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FakeZones").finish_non_exhaustive()
    }
}

impl FakeZones {
    /// No zones.
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts with the zone `info`, read through `source`; the watcher is not called.
    #[must_use]
    pub fn with(self, info: ZoneInfo, source: Arc<dyn FolderSource>) -> Self {
        locked(&self.zones).push((info, source));
        self
    }

    /// Starts with `files` as the files of the zone `key`; the watcher is not called.
    #[must_use]
    pub fn with_files(self, key: &ZoneKey, files: Arc<dyn ZoneFiles>) -> Self {
        self.set_files(key, files);
        self
    }

    /// Gives the zone `key` these files; never calls the watcher. They are answered while the zone is connected.
    pub fn set_files(&self, key: &ZoneKey, files: Arc<dyn ZoneFiles>) {
        locked(&self.files).insert(key.clone(), files);
    }

    /// Connects a zone (one with the same key is replaced) and calls the watcher.
    pub fn add(&self, info: ZoneInfo, source: Arc<dyn FolderSource>) {
        let mut zones = locked(&self.zones);
        zones.retain(|(existing, _)| existing.key != info.key);
        zones.push((info, source));
        drop(zones);
        self.notify();
    }

    /// Connects the volume `info` as it is when not mounted (`not_mounted`), read through `source` once it is mounted,
    /// and calls the watcher.
    pub fn add_not_mounted(&self, info: ZoneInfo, source: Arc<dyn FolderSource>) {
        let unmounted = not_mounted(&info);
        locked(&self.mounted).insert(unmounted.key.clone(), info);
        self.add(unmounted, source);
    }

    /// Disconnects the zone `key` and calls the watcher; an unknown key changes nothing and calls nothing.
    pub fn remove(&self, key: &ZoneKey) {
        let removed = {
            let mut zones = locked(&self.zones);
            let before = zones.len();
            zones.retain(|(existing, _)| existing.key != *key);
            zones.len() != before
        };
        if removed {
            self.notify();
        }
    }

    /// Sets the space of the zone `key`, as a volume filling up would; never calls the watcher, the engine learns it
    /// on its next read of the list. An unknown key changes nothing.
    pub fn set_space(&self, key: &ZoneKey, space: Option<Space>) {
        for (info, _) in locked(&self.zones).iter_mut().filter(|(info, _)| info.key == *key) {
            info.space = space;
        }
    }

    /// Sets the state of the zone `key`, as a volume that stops answering would, and calls the watcher; an unknown key
    /// changes nothing and calls nothing.
    pub fn set_state(&self, key: &ZoneKey, state: ZoneState) {
        let is_known = {
            let mut zones = locked(&self.zones);
            let zone = zones.iter_mut().find(|(info, _)| info.key == *key);
            zone.map(|(info, _)| info.state = state).is_some()
        };
        if is_known {
            self.notify();
        }
    }

    /// The zones `look_again` was asked for, in order.
    pub fn looks(&self) -> Vec<ZoneKey> {
        locked(&self.looks).clone()
    }

    /// Every later act on `key` is refused with `error`.
    pub fn refuse_acts(&self, key: &ZoneKey, error: DiskError) {
        locked(&self.acts).refusals.insert(key.clone(), error);
    }

    /// Acts wait at the gate returned, or until their token is set (`DiskError::Cancelled`).
    pub fn hold_acts(&self) -> Arc<Gate> {
        let gate = Arc::new(Gate::new());
        locked(&self.acts).held = Some(Arc::clone(&gate));
        gate
    }

    /// The acts asked so far, in order.
    pub fn acts(&self) -> Vec<(ZoneKey, ZoneAct)> {
        locked(&self.acts).asked.clone()
    }

    fn notify(&self) {
        let watcher = locked(&self.watcher).clone();
        if let Some(watcher) = watcher {
            watcher();
        }
    }
}

impl Zones for FakeZones {
    fn list(&self) -> Vec<ZoneInfo> {
        locked(&self.zones).iter().map(|(info, _)| info.clone()).collect()
    }

    fn source(&self, zone: &ZoneKey) -> Option<Arc<dyn FolderSource>> {
        let zones = locked(&self.zones);
        let found = zones.iter().find(|(info, _)| info.key == *zone && info.state != ZoneState::NotMounted);
        found.map(|(_, source)| Arc::clone(source))
    }

    fn files(&self, zone: &ZoneKey) -> Option<Arc<dyn ZoneFiles>> {
        let connected = locked(&self.zones).iter().any(|(info, _)| info.key == *zone);
        locked(&self.files).get(zone).filter(|_| connected).map(Arc::clone)
    }

    /// Only remembers what was asked: the space stays as `set_space` left it.
    fn look_again(&self, zone: &ZoneKey) {
        locked(&self.looks).push(zone.clone());
    }

    fn act(&self, zone: &ZoneKey, epoch: u64, act: ZoneAct, cancel: &CancelToken) -> Result<(), DiskError> {
        let (refusal, held) = {
            let mut acts = locked(&self.acts);
            acts.asked.push((zone.clone(), act));
            (acts.refusals.get(zone).cloned(), acts.held.clone())
        };
        if let Some(gate) = held
            && !gate.wait_or_cancel(cancel)
        {
            return Err(DiskError::Cancelled);
        }
        if let Some(error) = refusal {
            return Err(error);
        }
        let changed = {
            let mut zones = locked(&self.zones);
            let is_the_one = |(info, _): &(ZoneInfo, _)| info.key == *zone && info.epoch == epoch;
            let at = zones.iter().position(is_the_one).ok_or(DiskError::Gone)?;
            let info = zones[at].0.clone();
            let device = info.volume.map(|volume| volume.device);
            let before = zones.len();
            match act {
                ZoneAct::Eject => zones.retain(|(other, _)| {
                    other.key != *zone
                        && (device.is_none() || other.volume.as_ref().map(|volume| &volume.device) != device.as_ref())
                }),
                ZoneAct::Unmount => {
                    let mounted = zones[at].0.clone();
                    let unmounted = not_mounted(&mounted);
                    locked(&self.mounted).insert(unmounted.key.clone(), mounted);
                    zones[at].0 = unmounted;
                }
                ZoneAct::Mount => {
                    if let Some(mounted) = locked(&self.mounted).remove(zone) {
                        zones[at].0 = ZoneInfo { epoch: mounted.epoch + 1, ..mounted };
                    }
                }
            }
            zones.len() != before || zones[at].0.key != *zone
        };
        if changed {
            self.notify();
        }
        Ok(())
    }

    fn watch(&self, watcher: ZonesWatcher) {
        *locked(&self.watcher) = Some(Arc::from(watcher));
    }
}

/// The volume `mounted` as it is listed when it is not mounted: keyed `unmounted:<its key>`, an empty root, no space,
/// `NotMounted`, Mount its one act; its name, kind, device, UUID and epoch kept.
pub fn not_mounted(mounted: &ZoneInfo) -> ZoneInfo {
    let volume = mounted.volume.as_ref().map(|volume| VolumeInfo {
        kind: volume.kind,
        read_only: false,
        device: volume.device.clone(),
        acts: vec![ZoneAct::Mount],
        uuid: volume.uuid.clone(),
    });
    ZoneInfo {
        key: ZoneKey::new(format!("unmounted:{}", mounted.key.as_str())),
        root: PathBuf::new(),
        space: None,
        state: ZoneState::NotMounted,
        volume,
        ..mounted.clone()
    }
}

/// A startup-disk `ZoneInfo` named `name` with its root at `root`.
pub fn startup_disk(root: &Path, name: &str) -> ZoneInfo {
    ZoneInfo {
        key: ZoneKey::new(root.to_string_lossy()),
        kind: ZoneKind::StartupDisk,
        name: name.to_owned(),
        root: root.to_path_buf(),
        space: None,
        state: ZoneState::Ready,
        parts: None,
        epoch: 0,
        volume: None,
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use commander_core::{
        ByteSize, CancelToken, DiskError, FolderSource, Space, VolumeInfo, VolumeKind, ZoneAct, ZoneInfo, ZoneKey,
        ZoneKind, ZoneState, Zones,
    };

    use super::{FakeZones, not_mounted, startup_disk};
    use crate::{FakeFolderSource, MemoryZoneFiles};

    fn source() -> Arc<dyn FolderSource> {
        Arc::new(FakeFolderSource::new(Path::new("/fake"), &[]).unwrap())
    }

    fn counting(zones: &FakeZones) -> Arc<AtomicUsize> {
        let calls = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&calls);
        zones.watch(Box::new(move || {
            seen.fetch_add(1, Ordering::SeqCst);
        }));
        calls
    }

    /// A volume of the disk `device`, mounted at `root`, that can be ejected and unmounted.
    fn volume(root: &str, device: &str) -> ZoneInfo {
        let volume = VolumeInfo {
            kind: VolumeKind::Removable,
            read_only: false,
            device: device.to_owned(),
            acts: VolumeKind::Removable.acts().to_vec(),
            uuid: None,
        };
        ZoneInfo { kind: ZoneKind::Volume, volume: Some(volume), ..startup_disk(Path::new(root), root) }
    }

    fn keys(zones: &FakeZones) -> Vec<String> {
        zones.list().into_iter().map(|zone| zone.key.as_str().to_owned()).collect()
    }

    mod negative {
        use super::*;

        #[test]
        fn a_refused_or_cancelled_act_changes_nothing() {
            let zones = FakeZones::new().with(volume("/a", "disk4"), source());
            let calls = counting(&zones);
            let key = ZoneKey::new("/a");
            zones.refuse_acts(&key, DiskError::InUse { program: None });

            assert_eq!(
                zones.act(&key, 0, ZoneAct::Eject, &CancelToken::new()),
                Err(DiskError::InUse { program: None })
            );
            let gate = zones.hold_acts();
            let cancelled = CancelToken::new();
            cancelled.cancel();
            assert_eq!(zones.act(&key, 0, ZoneAct::Eject, &cancelled), Err(DiskError::Cancelled));
            assert_eq!(zones.act(&ZoneKey::new("/gone"), 0, ZoneAct::Eject, &cancelled), Err(DiskError::Cancelled));
            gate.open();
            assert_eq!(zones.act(&ZoneKey::new("/gone"), 0, ZoneAct::Eject, &cancelled), Err(DiskError::Gone));

            assert_eq!((keys(&zones), calls.load(Ordering::SeqCst)), (vec!["/a".to_owned()], 0));
            assert_eq!(zones.acts().len(), 4);
        }

        #[test]
        fn an_act_on_another_epoch_of_the_zone_is_gone_and_changes_nothing() {
            let zones = FakeZones::new().with(volume("/a", "disk4"), source());
            let calls = counting(&zones);

            for act in [ZoneAct::Eject, ZoneAct::Unmount, ZoneAct::Mount] {
                assert_eq!(
                    zones.act(&ZoneKey::new("/a"), 1, act, &CancelToken::new()),
                    Err(DiskError::Gone),
                    "{act:?}"
                );
            }

            assert_eq!((zones.list(), calls.load(Ordering::SeqCst)), (vec![volume("/a", "disk4")], 0));
        }

        #[test]
        fn removing_an_unknown_zone_changes_nothing() {
            let disk = startup_disk(Path::new("/fake"), "Disk");
            let zones = FakeZones::new().with(disk.clone(), source());
            let calls = counting(&zones);

            zones.remove(&startup_disk(Path::new("/other"), "Other").key);

            assert_eq!(zones.list(), [disk]);
            assert_eq!(calls.load(Ordering::SeqCst), 0);
        }

        #[test]
        fn the_state_of_an_unknown_zone_calls_no_watcher() {
            let disk = startup_disk(Path::new("/fake"), "Disk");
            let zones = FakeZones::new().with(disk.clone(), source());
            let calls = counting(&zones);

            zones.set_state(&startup_disk(Path::new("/other"), "Other").key, ZoneState::NotAnswering);

            assert_eq!((zones.list(), calls.load(Ordering::SeqCst)), (vec![disk], 0));
        }

        #[test]
        fn a_removed_zone_has_no_source() {
            let disk = startup_disk(Path::new("/fake"), "Disk");
            let zones = FakeZones::new().with(disk.clone(), source());

            zones.remove(&disk.key);

            assert!(zones.source(&disk.key).is_none());
            assert_eq!(zones.list(), []);
        }

        #[test]
        fn a_zone_has_files_only_when_given_and_while_it_is_connected() {
            let disk = startup_disk(Path::new("/fake"), "Disk");
            let other = startup_disk(Path::new("/other"), "Other");
            let files = Arc::new(MemoryZoneFiles::new(&[]));
            let zones = FakeZones::new()
                .with(disk.clone(), source())
                .with(other.clone(), source())
                .with_files(&other.key, files);
            let calls = counting(&zones);

            assert!(zones.files(&disk.key).is_none());
            assert!(zones.files(&other.key).is_some());
            zones.set_files(&disk.key, Arc::new(MemoryZoneFiles::new(&[])));
            assert!(zones.files(&disk.key).is_some());
            assert_eq!(calls.load(Ordering::SeqCst), 0);

            zones.remove(&other.key);
            assert!(zones.files(&other.key).is_none());
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn an_eject_takes_the_device_and_an_unmount_its_zone() {
            let zones = FakeZones::new()
                .with(startup_disk(Path::new("/"), "Disk"), source())
                .with(volume("/a", "disk4"), source())
                .with(volume("/b", "disk4"), source())
                .with(volume("/c", "disk5"), source())
                .with(volume("/d", "disk5"), source());
            let calls = counting(&zones);

            zones.act(&ZoneKey::new("/c"), 0, ZoneAct::Unmount, &CancelToken::new()).unwrap();
            zones.act(&ZoneKey::new("/a"), 0, ZoneAct::Eject, &CancelToken::new()).unwrap();

            assert_eq!(keys(&zones), ["/", "unmounted:/c", "/d"]);
            assert_eq!(calls.load(Ordering::SeqCst), 2);
            assert_eq!(zones.acts(), [(ZoneKey::new("/c"), ZoneAct::Unmount), (ZoneKey::new("/a"), ZoneAct::Eject)]);
        }

        #[test]
        fn an_unmounted_zone_is_not_mounted_and_a_mount_gives_another_zone() {
            let zones = FakeZones::new().with(volume("/a", "disk4"), source());
            let calls = counting(&zones);
            let (key, unmounted) = (ZoneKey::new("/a"), ZoneKey::new("unmounted:/a"));

            zones.act(&key, 0, ZoneAct::Unmount, &CancelToken::new()).unwrap();

            assert_eq!(zones.list(), [not_mounted(&volume("/a", "disk4"))]);
            assert_eq!(
                (zones.list()[0].key.clone(), zones.list()[0].state),
                (unmounted.clone(), ZoneState::NotMounted)
            );
            assert!(zones.source(&unmounted).is_none());
            zones.act(&unmounted, 0, ZoneAct::Mount, &CancelToken::new()).unwrap();
            assert_eq!(zones.list(), [ZoneInfo { epoch: 1, ..volume("/a", "disk4") }]);
            assert!(zones.source(&key).is_some());
            assert_eq!(calls.load(Ordering::SeqCst), 2);

            zones.add_not_mounted(volume("/b", "disk5"), source());
            zones.act(&ZoneKey::new("unmounted:/b"), 0, ZoneAct::Mount, &CancelToken::new()).unwrap();
            assert_eq!(keys(&zones), ["/a", "/b"]);
        }

        #[test]
        fn adding_a_zone_calls_the_watcher() {
            let zones = FakeZones::new();
            let calls = counting(&zones);
            let disk = startup_disk(Path::new("/fake"), "Disk");

            zones.add(disk.clone(), source());

            assert_eq!(calls.load(Ordering::SeqCst), 1);
            assert_eq!(zones.list(), std::slice::from_ref(&disk));
            assert!(zones.source(&disk.key).is_some());
        }

        #[test]
        fn a_watcher_may_read_the_zones_it_was_called_about() {
            let zones = Arc::new(FakeZones::new());
            let seen = Arc::new(AtomicUsize::new(0));
            let (reader, count) = (Arc::clone(&zones), Arc::clone(&seen));
            zones.watch(Box::new(move || count.store(reader.list().len(), Ordering::SeqCst)));

            zones.add(startup_disk(Path::new("/fake"), "Disk"), source());

            assert_eq!(seen.load(Ordering::SeqCst), 1);
        }

        #[test]
        fn setting_the_space_changes_the_list_and_calls_no_watcher() {
            let disk = startup_disk(Path::new("/fake"), "Disk");
            let zones = FakeZones::new().with(disk.clone(), source());
            let calls = counting(&zones);
            let space = Space { free: ByteSize::new(1), total: ByteSize::new(2) };

            zones.set_space(&disk.key, Some(space));

            assert_eq!(zones.list()[0].space, Some(space));
            assert_eq!(calls.load(Ordering::SeqCst), 0);
        }

        #[test]
        fn setting_the_state_changes_the_list_and_calls_the_watcher() {
            let disk = startup_disk(Path::new("/fake"), "Disk");
            let zones = FakeZones::new().with(disk.clone(), source());
            let calls = counting(&zones);

            zones.set_state(&disk.key, ZoneState::NotAnswering);

            assert_eq!((zones.list()[0].state, calls.load(Ordering::SeqCst)), (ZoneState::NotAnswering, 1));
        }

        #[test]
        fn a_look_again_is_remembered_and_calls_no_watcher() {
            let disk = startup_disk(Path::new("/fake"), "Disk");
            let zones = FakeZones::new().with(disk.clone(), source());
            let calls = counting(&zones);
            let gone = startup_disk(Path::new("/gone"), "Gone").key;

            for key in [&disk.key, &gone, &disk.key] {
                zones.look_again(key);
            }

            assert_eq!(zones.looks(), [disk.key.clone(), gone, disk.key]);
            assert_eq!(calls.load(Ordering::SeqCst), 0);
        }

        #[test]
        fn removing_a_zone_calls_the_watcher() {
            let disk = startup_disk(Path::new("/fake"), "Disk");
            let zones = FakeZones::new().with(disk.clone(), source());
            let calls = counting(&zones);

            zones.remove(&disk.key);

            assert_eq!(calls.load(Ordering::SeqCst), 1);
        }
    }
}
