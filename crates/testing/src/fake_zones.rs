//! A zone list in memory that tells its watcher when it changes.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex};

use commander_core::{FolderSource, Space, ZoneFiles, ZoneInfo, ZoneKey, ZoneKind, ZoneState, Zones, ZonesWatcher};

use crate::lock::locked;

/// A zone list in memory; implements `Zones`. `add` and `remove` call the watcher.
#[derive(Default)]
pub struct FakeZones {
    zones: Mutex<Vec<(ZoneInfo, Arc<dyn FolderSource>)>>,
    files: Mutex<BTreeMap<ZoneKey, Arc<dyn ZoneFiles>>>,
    watcher: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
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
        locked(&self.zones).iter().find(|(info, _)| info.key == *zone).map(|(_, source)| Arc::clone(source))
    }

    fn files(&self, zone: &ZoneKey) -> Option<Arc<dyn ZoneFiles>> {
        let connected = locked(&self.zones).iter().any(|(info, _)| info.key == *zone);
        locked(&self.files).get(zone).filter(|_| connected).map(Arc::clone)
    }

    fn watch(&self, watcher: ZonesWatcher) {
        *locked(&self.watcher) = Some(Arc::from(watcher));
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
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use commander_core::{ByteSize, FolderSource, Space, Zones};

    use super::{FakeZones, startup_disk};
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

    mod negative {
        use super::*;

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
        fn removing_a_zone_calls_the_watcher() {
            let disk = startup_disk(Path::new("/fake"), "Disk");
            let zones = FakeZones::new().with(disk.clone(), source());
            let calls = counting(&zones);

            zones.remove(&disk.key);

            assert_eq!(calls.load(Ordering::SeqCst), 1);
        }
    }
}
