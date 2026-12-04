//! The startup disk as the only zone.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use commander_core::{FolderSource, ZoneInfo, ZoneKey, ZoneKind, Zones, ZonesWatcher};

use crate::LocalFolderSource;

/// The startup disk as the only zone: key `/`, kind `StartupDisk`, root `/`, no space yet; its name is the entry of
/// `volumes` that is a link to `/` (`/Volumes/Macintosh HD`), else `/`.
pub struct StartupDiskZones {
    volumes: PathBuf,
    root: PathBuf,
    watcher: Mutex<Option<ZonesWatcher>>,
}

impl StartupDiskZones {
    /// Zones over the folder of `volumes` and the startup disk's `root`; the app passes `/Volumes` and `/`.
    pub fn new(volumes: PathBuf, root: PathBuf) -> Self {
        Self { volumes, root, watcher: Mutex::new(None) }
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
        ZoneKey::new(self.root.to_string_lossy())
    }

    fn root_name(&self) -> String {
        self.root.to_string_lossy().into_owned()
    }
}

fn is_link_to(path: &Path, root: &Path) -> bool {
    let is_link = fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink());
    is_link && fs::canonicalize(path).is_ok_and(|target| target == root)
}

impl fmt::Debug for StartupDiskZones {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StartupDiskZones")
            .field("volumes", &self.volumes)
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

impl Zones for StartupDiskZones {
    fn list(&self) -> Vec<ZoneInfo> {
        vec![ZoneInfo {
            key: self.key(),
            kind: ZoneKind::StartupDisk,
            name: self.name(),
            root: self.root.clone(),
            space: None,
        }]
    }

    fn source(&self, zone: &ZoneKey) -> Option<Arc<dyn FolderSource>> {
        (*zone == self.key()).then(|| Arc::new(LocalFolderSource) as Arc<dyn FolderSource>)
    }

    /// Keeps the watcher and never calls it: this zone list does not change.
    fn watch(&self, watcher: ZonesWatcher) {
        *self.watcher.lock().unwrap_or_else(PoisonError::into_inner) = Some(watcher);
    }
}

#[cfg(test)]
mod tests {
    mod negative {
        use commander_core::Zones;
        use commander_testing::{FixtureTree, Node};

        use super::super::StartupDiskZones;

        #[test]
        fn without_a_link_to_the_root_the_startup_disk_is_named_by_its_path() {
            let tree = FixtureTree::build(&[Node::Folder("volumes"), Node::Folder("disk")]).unwrap();
            let root = tree.root().join("disk");
            let zones = StartupDiskZones::new(tree.root().join("volumes"), root.clone());
            assert_eq!(zones.list()[0].name, root.to_string_lossy());
        }
    }

    mod positive {
        use std::os::unix::fs::symlink;

        use commander_core::{ZoneKey, ZoneKind, Zones};
        use commander_testing::{FixtureTree, Node};

        use super::super::StartupDiskZones;

        #[test]
        fn names_the_startup_disk_from_its_volumes_link() {
            let tree =
                FixtureTree::build(&[Node::Folder("volumes"), Node::Folder("disk"), Node::Folder("volumes/Other")])
                    .unwrap();
            let root = tree.root().join("disk");
            symlink(&root, tree.root().join("volumes/Macintosh HD")).unwrap();
            let zones = StartupDiskZones::new(tree.root().join("volumes"), root);
            assert_eq!(zones.list()[0].name, "Macintosh HD");
        }

        #[test]
        fn the_startup_disk_is_the_only_zone() {
            let tree = FixtureTree::build(&[Node::Folder("volumes"), Node::Folder("disk")]).unwrap();
            let root = tree.root().join("disk");
            let zones = StartupDiskZones::new(tree.root().join("volumes"), root.clone());
            let listed = zones.list();
            assert_eq!(listed.len(), 1);
            assert_eq!(listed[0].kind, ZoneKind::StartupDisk);
            assert_eq!(listed[0].root, root);
            assert_eq!(listed[0].space, None);
            assert!(zones.source(&listed[0].key).is_some());
            assert!(zones.source(&ZoneKey::new("elsewhere")).is_none());
        }
    }
}
