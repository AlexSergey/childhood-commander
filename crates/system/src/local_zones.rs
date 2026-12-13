//! The startup disk and the mounted volumes as zones.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use commander_core::{FolderSource, ZoneInfo, ZoneKey, ZoneKind, ZoneState, Zones, ZonesWatcher};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};

use crate::LocalFolderSource;
use crate::probe::VolumeProbe;

/// The startup disk, then every mounted volume, each with its space read through the probe.
///
/// The startup disk: key and root `startup_root`; its name is the entry of `volumes` that is a link to it
/// (`/Volumes/Macintosh HD`), else its path. A volume: an entry of `volumes` that is a folder (not a link, not a
/// dot-name) on another device than `volumes` itself; key and root its path, name its folder's name.
///
/// `watch` starts one file-event watcher on `volumes` (not recursive), kept for the life of the zones.
pub struct LocalZones {
    volumes: PathBuf,
    root: PathBuf,
    probe: Arc<dyn VolumeProbe>,
    watcher: Mutex<Option<RecommendedWatcher>>,
}

impl LocalZones {
    /// Zones over the folder of `volumes` and the startup disk's `startup_root`, asking `probe` about devices and
    /// space; the app passes `/Volumes`, `/` and the `SystemProbe`.
    pub fn new(volumes: PathBuf, startup_root: PathBuf, probe: Arc<dyn VolumeProbe>) -> Self {
        Self { volumes, root: startup_root, probe, watcher: Mutex::new(None) }
    }

    /// Whether the volumes folder is watched: false before `watch`, or when the watcher could not start.
    pub fn live(&self) -> bool {
        self.watcher.lock().unwrap_or_else(PoisonError::into_inner).is_some()
    }

    /// A watcher on the volumes folder that calls `watcher` on every event it reads; an error event is ignored.
    fn start(&self, watcher: ZonesWatcher) -> notify::Result<RecommendedWatcher> {
        let mut started = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            if event.is_ok() {
                watcher();
            }
        })?;
        started.watch(&self.volumes, RecursiveMode::NonRecursive)?;
        Ok(started)
    }

    fn startup_disk(&self) -> ZoneInfo {
        ZoneInfo {
            key: self.key(),
            kind: ZoneKind::StartupDisk,
            name: self.name(),
            root: self.root.clone(),
            space: self.probe.space(&self.root),
            state: ZoneState::Ready,
            parts: None,
        }
    }

    /// The mounted volumes, by path.
    fn volume_paths(&self) -> Vec<PathBuf> {
        let Some(own) = self.probe.device(&self.volumes) else { return Vec::new() };
        let Ok(entries) = fs::read_dir(&self.volumes) else { return Vec::new() };
        let mut paths: Vec<PathBuf> =
            entries.flatten().map(|entry| entry.path()).filter(|path| self.is_volume(path, own)).collect();
        paths.sort();
        paths
    }

    fn is_volume(&self, path: &Path, own: u64) -> bool {
        let visible = path.file_name().is_some_and(|name| !name.to_string_lossy().starts_with('.'));
        let folder = fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_dir());
        visible && folder && self.probe.device(path).is_some_and(|device| device != own)
    }

    fn volume(&self, path: PathBuf) -> ZoneInfo {
        ZoneInfo {
            key: key_of(&path),
            kind: ZoneKind::Volume,
            name: path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(),
            space: self.probe.space(&path),
            root: path,
            state: ZoneState::Ready,
            parts: None,
        }
    }

    fn name(&self) -> String {
        let Ok(root) = fs::canonicalize(&self.root) else { return self.root_name() };
        let Ok(entries) = fs::read_dir(&self.volumes) else { return self.root_name() };
        let mut names: Vec<String> = entries
            .flatten()
            .filter(|entry| is_link_to(&entry.path(), &root))
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names.into_iter().next().unwrap_or_else(|| self.root_name())
    }

    fn key(&self) -> ZoneKey {
        key_of(&self.root)
    }

    fn root_name(&self) -> String {
        self.root.to_string_lossy().into_owned()
    }
}

fn key_of(path: &Path) -> ZoneKey {
    ZoneKey::new(path.to_string_lossy())
}

fn is_link_to(path: &Path, root: &Path) -> bool {
    let is_link = fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink());
    is_link && fs::canonicalize(path).is_ok_and(|target| target == root)
}

impl fmt::Debug for LocalZones {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LocalZones").field("volumes", &self.volumes).field("root", &self.root).finish_non_exhaustive()
    }
}

impl Zones for LocalZones {
    fn list(&self) -> Vec<ZoneInfo> {
        let mut zones = vec![self.startup_disk()];
        zones.extend(self.volume_paths().into_iter().map(|path| self.volume(path)));
        zones
    }

    fn source(&self, zone: &ZoneKey) -> Option<Arc<dyn FolderSource>> {
        let listed = *zone == self.key() || self.volume_paths().iter().any(|path| key_of(path) == *zone);
        listed.then(|| Arc::new(LocalFolderSource) as Arc<dyn FolderSource>)
    }

    /// Calls `watcher` on any file event in the volumes folder; a watcher that cannot start leaves the zones listed
    /// without live updates (`live` is false).
    fn watch(&self, watcher: ZonesWatcher) {
        let started = self.start(watcher).ok();
        *self.watcher.lock().unwrap_or_else(PoisonError::into_inner) = started;
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};

    use commander_core::{ByteSize, Space, Zones};
    use commander_testing::{FixtureTree, Node};

    use super::LocalZones;
    use crate::probe::VolumeProbe;

    /// Devices and spaces by path; a path it does not know has neither.
    #[derive(Default)]
    struct FakeProbe {
        devices: Mutex<BTreeMap<PathBuf, u64>>,
        spaces: BTreeMap<PathBuf, Space>,
    }

    impl FakeProbe {
        fn device_of(self, path: &Path, device: u64) -> Self {
            self.devices.lock().unwrap().insert(path.to_path_buf(), device);
            self
        }

        fn space_of(mut self, path: &Path, space: Space) -> Self {
            self.spaces.insert(path.to_path_buf(), space);
            self
        }

        fn forget_device(&self, path: &Path) {
            self.devices.lock().unwrap().remove(path);
        }
    }

    impl VolumeProbe for FakeProbe {
        fn device(&self, path: &Path) -> Option<u64> {
            self.devices.lock().unwrap().get(path).copied()
        }

        fn space(&self, path: &Path) -> Option<Space> {
            self.spaces.get(path).copied()
        }
    }

    fn space(free: u64, total: u64) -> Space {
        Space { free: ByteSize::new(free), total: ByteSize::new(total) }
    }

    /// A temporary tree with the folders `volumes` and `disk` (the startup disk), plus `nodes`.
    fn tree(nodes: &[Node<'_>]) -> FixtureTree {
        let mut all = vec![Node::Folder("volumes"), Node::Folder("disk")];
        all.extend_from_slice(nodes);
        FixtureTree::build(&all).unwrap()
    }

    /// The zones over the tree's `volumes` and `disk`; the probe puts `volumes` on device 1.
    fn zones_with(tree: &FixtureTree, probe: FakeProbe) -> (LocalZones, Arc<FakeProbe>) {
        let probe = Arc::new(probe.device_of(&tree.root().join("volumes"), 1));
        let zones = LocalZones::new(tree.root().join("volumes"), tree.root().join("disk"), Arc::clone(&probe) as _);
        (zones, probe)
    }

    fn volume_names(zones: &LocalZones) -> Vec<String> {
        zones.list().into_iter().skip(1).map(|zone| zone.name).collect()
    }

    mod negative {
        use std::os::unix::fs::symlink;

        use commander_core::ZoneKey;

        use super::*;

        #[test]
        fn without_a_link_to_the_root_the_startup_disk_is_named_by_its_path() {
            let tree = tree(&[]);
            let (zones, _) = zones_with(&tree, FakeProbe::default());
            assert_eq!(zones.list()[0].name, tree.root().join("disk").to_string_lossy());
        }

        #[test]
        fn a_link_to_the_root_is_not_a_volume() {
            let tree = tree(&[]);
            let link = tree.root().join("volumes/Macintosh HD");
            symlink(tree.root().join("disk"), &link).unwrap();
            let (zones, _) = zones_with(&tree, FakeProbe::default().device_of(&link, 2));
            assert_eq!(volume_names(&zones), Vec::<String>::new());
        }

        #[test]
        fn a_dot_folder_is_not_a_volume() {
            let tree = tree(&[Node::Folder("volumes/.hidden")]);
            let probe = FakeProbe::default().device_of(&tree.root().join("volumes/.hidden"), 2);
            let (zones, _) = zones_with(&tree, probe);
            assert_eq!(volume_names(&zones), Vec::<String>::new());
        }

        #[test]
        fn a_folder_on_the_same_device_is_not_a_volume() {
            let tree = tree(&[Node::Folder("volumes/Plain")]);
            let probe = FakeProbe::default().device_of(&tree.root().join("volumes/Plain"), 1);
            let (zones, _) = zones_with(&tree, probe);
            assert_eq!(volume_names(&zones), Vec::<String>::new());
        }

        #[test]
        fn a_file_is_not_a_volume() {
            let tree = tree(&[Node::File("volumes/notes.txt", 3)]);
            let probe = FakeProbe::default().device_of(&tree.root().join("volumes/notes.txt"), 2);
            let (zones, _) = zones_with(&tree, probe);
            assert_eq!(volume_names(&zones), Vec::<String>::new());
        }

        #[test]
        fn a_folder_without_a_device_is_not_a_volume() {
            let tree = tree(&[Node::Folder("volumes/Unreadable")]);
            let (zones, _) = zones_with(&tree, FakeProbe::default());
            assert_eq!(volume_names(&zones), Vec::<String>::new());
        }

        #[test]
        fn the_space_is_none_when_the_probe_says_none() {
            let tree = tree(&[Node::Folder("volumes/Stick")]);
            let probe = FakeProbe::default().device_of(&tree.root().join("volumes/Stick"), 2);
            let (zones, _) = zones_with(&tree, probe);
            let listed = zones.list();
            assert_eq!(listed.len(), 2);
            assert!(listed.iter().all(|zone| zone.space.is_none()), "{listed:?}");
        }

        #[test]
        fn a_key_no_longer_listed_has_no_source() {
            let tree = tree(&[Node::Folder("volumes/Stick")]);
            let stick = tree.root().join("volumes/Stick");
            let (zones, probe) = zones_with(&tree, FakeProbe::default().device_of(&stick, 2));
            let key = zones.list()[1].key.clone();
            assert!(zones.source(&key).is_some());

            probe.forget_device(&stick);

            assert!(zones.source(&key).is_none());
            assert!(zones.source(&ZoneKey::new("elsewhere")).is_none());
        }
    }

    mod positive {
        use std::os::unix::fs::symlink;

        use commander_core::ZoneKind;

        use super::*;

        #[test]
        fn names_the_startup_disk_from_its_volumes_link() {
            let tree = tree(&[Node::Folder("volumes/Other")]);
            symlink(tree.root().join("disk"), tree.root().join("volumes/Macintosh HD")).unwrap();
            let (zones, _) = zones_with(&tree, FakeProbe::default());
            assert_eq!(zones.list()[0].name, "Macintosh HD");
        }

        #[test]
        fn a_folder_on_another_device_is_a_volume() {
            let tree = tree(&[Node::Folder("volumes/Stick")]);
            let stick = tree.root().join("volumes/Stick");
            let probe = FakeProbe::default().device_of(&stick, 2).space_of(&stick, space(3, 8));
            let (zones, _) = zones_with(&tree, probe);
            let listed = zones.list();
            assert_eq!(listed.len(), 2);
            let volume = &listed[1];
            assert_eq!(volume.kind, ZoneKind::Volume);
            assert_eq!(volume.name, "Stick");
            assert_eq!(volume.root, stick);
            assert_eq!(volume.key.as_str(), stick.to_string_lossy());
            assert_eq!(volume.space, Some(space(3, 8)));
            assert!(zones.source(&volume.key).is_some());
        }

        #[test]
        fn the_startup_disk_comes_first_with_its_space() {
            let tree = tree(&[Node::Folder("volumes/Stick")]);
            let (disk, stick) = (tree.root().join("disk"), tree.root().join("volumes/Stick"));
            let probe = FakeProbe::default().device_of(&stick, 2).space_of(&disk, space(5, 10));
            let (zones, _) = zones_with(&tree, probe);
            let listed = zones.list();
            assert_eq!(listed[0].kind, ZoneKind::StartupDisk);
            assert_eq!(listed[0].root, disk);
            assert_eq!(listed[0].space, Some(space(5, 10)));
            assert!(zones.source(&listed[0].key).is_some());
            assert_eq!(listed[1].kind, ZoneKind::Volume);
        }
    }
}
