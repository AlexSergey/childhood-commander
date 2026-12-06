//! `LocalZones` watching a temporary volumes folder through the system's file events.

use helpers::*;

#[cfg(test)]
mod helpers {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::mpsc::{Receiver, channel};

    use commander_core::Zones;
    use commander_system::{LocalZones, SystemProbe};
    use commander_testing::FixtureTree;

    /// The zones over `volumes`, with the startup disk at `root`.
    pub(crate) fn zones(volumes: PathBuf, root: PathBuf) -> LocalZones {
        LocalZones::new(volumes, root, Arc::new(SystemProbe))
    }

    /// The zones over an empty fixture tree's canonical root as the volumes folder, watched; the events come on the
    /// receiver. The tree is built before the zones, so its own creation is not a change.
    pub(crate) fn watched() -> (FixtureTree, LocalZones, PathBuf, Receiver<()>) {
        let tree = FixtureTree::build(&[]).unwrap();
        let volumes = fs::canonicalize(tree.root()).unwrap();
        let zones = zones(volumes.clone(), volumes.clone());
        let (sender, events) = channel();
        zones.watch(Box::new(move || {
            let _ = sender.send(());
        }));
        (tree, zones, volumes, events)
    }
}

mod negative {
    use std::sync::mpsc::RecvTimeoutError;
    use std::time::Duration;

    use commander_core::{ZoneKind, Zones};
    use commander_testing::FixtureTree;

    use super::*;

    #[test]
    fn a_missing_volumes_folder_lists_the_zones_but_is_not_live() {
        let tree = FixtureTree::build(&[]).unwrap();
        let zones = zones(tree.root().join("missing"), tree.root().to_path_buf());

        zones.watch(Box::new(|| {}));

        assert!(!zones.live());
        let listed = zones.list();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].kind, ZoneKind::StartupDisk);
    }

    #[test]
    fn the_watcher_is_not_called_before_a_change() {
        let (_tree, zones, _, events) = watched();
        assert!(zones.live());
        assert_eq!(events.recv_timeout(Duration::from_millis(500)), Err(RecvTimeoutError::Timeout));
    }
}

mod positive {
    use std::fs;
    use std::time::Duration;

    use super::*;

    #[test]
    fn creating_a_folder_in_the_volumes_folder_calls_the_watcher() {
        let (_tree, zones, volumes, events) = watched();

        fs::create_dir(volumes.join("Stick")).unwrap();

        assert_eq!(events.recv_timeout(Duration::from_secs(10)), Ok(()));
        assert!(zones.live());
    }
}
