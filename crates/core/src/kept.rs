//! What the navigation keeps between launches, and where it is kept.

use std::path::{Path, PathBuf};

use crate::favourites::Favourites;
use crate::history::History;
use crate::ids::PanelId;
use crate::settings::StoreError;
use crate::zone::ZoneKey;

/// A folder as it is kept: the zone's stable key, the volume's UUID when it has one, the path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptFolder {
    /// The zone's stable key.
    pub zone: ZoneKey,
    /// The volume's UUID, when it has one.
    pub volume: Option<String>,
    /// The folder's path.
    pub path: PathBuf,
}

impl KeptFolder {
    /// Whether both are on one volume: the same UUID; or, either without one, the same key.
    pub fn same_volume(&self, other: &KeptFolder) -> bool {
        match (&self.volume, &other.volume) {
            (Some(one), Some(another)) => one == another,
            _ => self.zone == other.zone,
        }
    }

    /// The path below the zone's root: `path` below the key read as a path (a disk zone's key is its mount point,
    /// `/` for the startup disk); `path` itself when the key is not above it (a phone's storage).
    pub fn inner_path(&self) -> &Path {
        self.path.strip_prefix(self.zone.as_str()).unwrap_or(&self.path)
    }
}

/// One panel as it is kept: its folder (`None`: the home folder), its back and forward, its mask.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeptPanel {
    /// The folder shown; `None`: the home folder.
    pub folder: Option<KeptFolder>,
    /// Its back and forward.
    pub history: History<KeptFolder>,
    /// Its mask, when it has one.
    pub mask: Option<String>,
}

/// Both panels, the active one and the recent folders (newest first, at most `RECENT_FOLDERS`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptSession {
    /// The left panel.
    pub left: KeptPanel,
    /// The right panel.
    pub right: KeptPanel,
    /// The active panel.
    pub active: PanelId,
    /// The recent folders, newest first.
    pub recent: Vec<KeptFolder>,
}

/// Both panels default, the left one active, no recent folder (`PanelId` has no default).
impl Default for KeptSession {
    fn default() -> Self {
        Self { left: KeptPanel::default(), right: KeptPanel::default(), active: PanelId::Left, recent: Vec::new() }
    }
}

impl KeptSession {
    /// The panel `panel` as kept.
    pub fn panel(&self, panel: PanelId) -> &KeptPanel {
        match panel {
            PanelId::Left => &self.left,
            PanelId::Right => &self.right,
        }
    }
}

/// Where the navigation is kept; `commander-store` keeps it in two files, `commander-testing` in memory. A missing
/// file is the default; `NewerVersion` is never written over; a broken file is kept aside before the next save.
pub trait NavigationStore: Send + Sync {
    /// The session; a missing file is the default session.
    fn load_session(&self) -> Result<KeptSession, StoreError>;
    /// Writes the session; a file of a newer version is never written over (`NewerVersion`), a broken one is kept
    /// aside first.
    fn save_session(&self, session: &KeptSession) -> Result<(), StoreError>;
    /// The favourites; a missing file is the empty list. `Broken` for a file that does not read, `NewerVersion` for a
    /// newer one.
    fn load_favourites(&self) -> Result<Favourites, StoreError>;
    /// Writes the list; a newer file is never written over (`NewerVersion`); a broken one is kept aside first.
    fn save_favourites(&self, favourites: &Favourites) -> Result<(), StoreError>;
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::KeptFolder;
    use crate::zone::ZoneKey;

    fn kept(zone: &str, volume: Option<&str>, path: &str) -> KeptFolder {
        KeptFolder { zone: ZoneKey::new(zone), volume: volume.map(str::to_owned), path: path.into() }
    }

    const ONE: &str = "6F9619FF-8B86-D011-B42D-00C04FC964FF";
    const OTHER: &str = "0E984725-C51C-4BF4-9960-E1C80E27ABA0";

    mod negative {
        use super::*;

        #[test]
        fn two_uuids_are_two_volumes_at_one_mount_point() {
            let one = kept("/Volumes/STICK", Some(ONE), "/Volumes/STICK/Photos");
            let other = kept("/Volumes/STICK", Some(OTHER), "/Volumes/STICK/Photos");

            assert!(!one.same_volume(&other));
            assert!(!kept("/Volumes/CARD", None, "/Volumes/CARD").same_volume(&one));
        }

        #[test]
        fn a_phones_path_is_its_own_inner_path() {
            assert_eq!(kept("phone:1", None, "/DCIM/Camera").inner_path(), Path::new("/DCIM/Camera"));
            assert_eq!(kept("/Volumes/STICK", None, "/Volumes/STICKY").inner_path(), Path::new("/Volumes/STICKY"));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn one_uuid_is_one_volume_at_two_mount_points() {
            let first = kept("/Volumes/STICK", Some(ONE), "/Volumes/STICK/Photos");
            let second = kept("/Volumes/STICK 1", Some(ONE), "/Volumes/STICK 1/Photos");

            assert!(first.same_volume(&second));
            assert_eq!(first.inner_path(), Path::new("Photos"));
            assert_eq!(second.inner_path(), Path::new("Photos"));
        }

        #[test]
        fn a_folder_without_a_uuid_is_on_the_volume_of_its_key() {
            let unknown = kept("/Volumes/STICK", None, "/Volumes/STICK/Photos");

            assert!(unknown.same_volume(&kept("/Volumes/STICK", Some(ONE), "/Volumes/STICK")));
            assert!(unknown.same_volume(&kept("/Volumes/STICK", None, "/Volumes/STICK/Music")));
            assert_eq!(kept("/", None, "/Users/me").inner_path(), Path::new("Users/me"));
            assert_eq!(kept("/Volumes/STICK", None, "/Volumes/STICK").inner_path(), Path::new(""));
        }
    }
}
