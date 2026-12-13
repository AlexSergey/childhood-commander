//! The places the user's files live in, and the port that reports them.

use std::path::PathBuf;
use std::sync::Arc;

use serde::Serialize;
use ts_rs::TS;

use crate::ids::ZoneId;
use crate::size::ByteSize;
use crate::source::{FolderSource, SourceError};
use crate::text::Text;
use crate::zone_files::ZoneFiles;

/// What a zone is: its icon and its place in the tabs' order. More kinds come with their plans.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum ZoneKind {
    /// The disk the system starts from.
    StartupDisk,
    /// A mounted volume other than the startup disk.
    Volume,
    /// A connected phone.
    Phone,
    /// A server reached over the network.
    Remote,
}

impl ZoneKind {
    /// Whether the zone's paths are paths of the Mac's file system: the startup disk and the volumes.
    pub fn is_on_disk(self) -> bool {
        matches!(self, Self::StartupDisk | Self::Volume)
    }
}

/// The free and the total space of a zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Space {
    /// Bytes still free.
    pub free: ByteSize,
    /// Bytes in all.
    pub total: ByteSize,
}

/// The two halves of the name of a zone that is one storage of a device: a tab with little room shortens the device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ZoneParts {
    /// What the device is called, the same for all its storages.
    pub device: String,
    /// What tells this storage from the device's others.
    pub storage: String,
}

/// A zone as the UI draws it; `name` is the system's name of the place (user data, not a text key).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ZoneView {
    /// The zone's session id.
    pub id: ZoneId,
    /// What the zone is.
    pub kind: ZoneKind,
    /// The system's name of the place.
    pub name: String,
    /// The halves of `name`, when the zone is one storage of a device.
    pub parts: Option<ZoneParts>,
    /// Free and total space, when the zone knows them.
    pub space: Option<Space>,
    /// Why the zone cannot be used now, in the core's words; `None` when it can.
    pub notice: Option<Text>,
}

/// The port's stable name of a zone (a mount point, a device id); the engine maps it to a session `ZoneId`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ZoneKey(String);

impl ZoneKey {
    /// Wraps the port's name of a zone.
    pub fn new(key: impl Into<String>) -> Self {
        Self(key.into())
    }

    /// The name as a string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Whether a zone can be used now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ZoneState {
    /// Its folders can be opened.
    #[default]
    Ready,
    /// A phone that shows no storage: the access to its files is not allowed yet, or its USB mode is not File transfer.
    /// The two look the same. A locked screen alone is not this: a phone that answers is `Ready`.
    Locked,
    /// A phone that shows only its debugging interface. Not seen on the first phone: charging only, it was `Locked`.
    Charging,
    /// Another program holds the phone.
    Busy,
    /// It stopped answering.
    Silent,
}

impl ZoneState {
    /// What an open of the zone is refused with; `None` when it is ready.
    pub fn refusal(self) -> Option<SourceError> {
        match self {
            Self::Ready => None,
            Self::Locked => Some(SourceError::Locked),
            Self::Charging => Some(SourceError::Charging),
            Self::Busy => Some(SourceError::Busy),
            Self::Silent => Some(SourceError::Silent),
        }
    }
}

/// A zone as the port reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZoneInfo {
    /// The port's stable name of the zone.
    pub key: ZoneKey,
    /// What the zone is.
    pub kind: ZoneKind,
    /// The system's name of the place.
    pub name: String,
    /// The zone's root folder.
    pub root: PathBuf,
    /// Free and total space, when the zone knows them.
    pub space: Option<Space>,
    /// Whether it can be used now; a place on the disk always is `Ready`.
    pub state: ZoneState,
    /// The halves of `name`, when the zone is one storage of a device.
    pub parts: Option<ZoneParts>,
}

/// Called by a `Zones` adapter when its list may have changed; the engine reads `list()` again.
pub type ZonesWatcher = Box<dyn Fn() + Send + Sync>;

/// What is connected: the startup disk first, then volumes, later phones and servers.
pub trait Zones: Send + Sync {
    /// The zones that are connected now.
    fn list(&self) -> Vec<ZoneInfo>;
    /// The source that reads `zone`, or `None` when it is gone.
    fn source(&self, zone: &ZoneKey) -> Option<Arc<dyn FolderSource>>;
    /// The files of `zone` for the operations; `None` for a zone on the disk and for one that is gone.
    fn files(&self, zone: &ZoneKey) -> Option<Arc<dyn ZoneFiles>> {
        let _ = zone;
        None
    }
    /// Sets the watcher; replaces an earlier one.
    fn watch(&self, watcher: ZonesWatcher);
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::{CancelToken, Capabilities, ListingSink, SourceError};

    struct NoSource;

    impl FolderSource for NoSource {
        fn capabilities(&self) -> Capabilities {
            Capabilities::none()
        }

        fn list(&self, _: &std::path::Path, _: &CancelToken, _: &mut dyn ListingSink) -> Result<(), SourceError> {
            Ok(())
        }
    }

    struct OneZone;

    impl Zones for OneZone {
        fn list(&self) -> Vec<ZoneInfo> {
            vec![ZoneInfo {
                key: ZoneKey::new("/"),
                kind: ZoneKind::StartupDisk,
                name: "Disk".to_owned(),
                root: PathBuf::from("/"),
                space: None,
                state: ZoneState::Ready,
                parts: None,
            }]
        }

        fn source(&self, _: &ZoneKey) -> Option<Arc<dyn FolderSource>> {
            Some(Arc::new(NoSource))
        }

        fn watch(&self, watcher: ZonesWatcher) {
            watcher();
        }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_phone_and_a_server_are_not_on_disk() {
            assert!(!ZoneKind::Phone.is_on_disk());
            assert!(!ZoneKind::Remote.is_on_disk());
        }

        #[test]
        fn zones_have_no_files_unless_told() {
            assert!(OneZone.files(&ZoneKey::new("/")).is_none());
        }

        #[test]
        fn a_ready_zone_has_no_refusal() {
            assert_eq!(ZoneState::Ready.refusal(), None);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_startup_disk_and_a_volume_are_on_disk() {
            assert!(ZoneKind::StartupDisk.is_on_disk());
            assert!(ZoneKind::Volume.is_on_disk());
        }

        #[test]
        fn zone_kinds_order_startup_disk_first() {
            let mut kinds = [ZoneKind::Remote, ZoneKind::Volume, ZoneKind::Phone, ZoneKind::StartupDisk];
            kinds.sort();
            assert_eq!(kinds, [ZoneKind::StartupDisk, ZoneKind::Volume, ZoneKind::Phone, ZoneKind::Remote]);
        }

        #[test]
        fn a_zone_is_ready_unless_said_otherwise() {
            assert_eq!(ZoneState::default(), ZoneState::Ready);
        }

        #[test]
        fn every_other_state_has_its_refusal() {
            let refusals = [
                (ZoneState::Locked, SourceError::Locked),
                (ZoneState::Charging, SourceError::Charging),
                (ZoneState::Busy, SourceError::Busy),
                (ZoneState::Silent, SourceError::Silent),
            ];
            for (state, refusal) in refusals {
                assert_eq!(state.refusal(), Some(refusal));
            }
        }

        #[test]
        fn zone_view_serializes_camel_case() {
            let view = ZoneView {
                id: ZoneId::new(1),
                kind: ZoneKind::StartupDisk,
                name: "Disk".to_owned(),
                parts: None,
                space: Some(Space { free: ByteSize::new(2), total: ByteSize::new(5) }),
                notice: None,
            };
            assert_eq!(
                serde_json::to_string(&view).unwrap(),
                r#"{"id":1,"kind":"startup-disk","name":"Disk","parts":null,"space":{"free":2,"total":5},"notice":null}"#
            );
            let phone = ZoneView {
                id: ZoneId::new(3),
                kind: ZoneKind::Phone,
                name: "My phone".to_owned(),
                parts: None,
                space: None,
                notice: Some(Text::new(SourceError::Locked.text())),
            };
            assert_eq!(
                serde_json::to_string(&phone).unwrap(),
                r#"{"id":3,"kind":"phone","name":"My phone","parts":null,"space":null,"notice":{"key":"core.source.locked","args":{}}}"#
            );
            let parts = ZoneParts { device: "My phone".to_owned(), storage: "Card".to_owned() };
            assert_eq!(serde_json::to_string(&parts).unwrap(), r#"{"device":"My phone","storage":"Card"}"#);
        }

        #[test]
        fn zones_is_object_safe() {
            let zones: Arc<dyn Zones> = Arc::new(OneZone);
            let key = zones.list().remove(0).key;
            assert!(zones.source(&key).is_some());
        }
    }
}
