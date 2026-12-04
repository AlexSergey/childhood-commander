//! The places the user's files live in, and the port that reports them.

use std::path::PathBuf;
use std::sync::Arc;

use serde::Serialize;
use ts_rs::TS;

use crate::ids::ZoneId;
use crate::size::ByteSize;
use crate::source::FolderSource;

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

/// The free and the total space of a zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Space {
    /// Bytes still free.
    pub free: ByteSize,
    /// Bytes in all.
    pub total: ByteSize,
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
    /// Free and total space, when the zone knows them.
    pub space: Option<Space>,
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
}

/// Called by a `Zones` adapter when its list may have changed; the engine reads `list()` again.
pub type ZonesWatcher = Box<dyn Fn() + Send + Sync>;

/// What is connected: the startup disk first, then volumes, later phones and servers.
pub trait Zones: Send + Sync {
    /// The zones that are connected now.
    fn list(&self) -> Vec<ZoneInfo>;
    /// The source that reads `zone`, or `None` when it is gone.
    fn source(&self, zone: &ZoneKey) -> Option<Arc<dyn FolderSource>>;
    /// Sets the watcher; replaces an earlier one.
    fn watch(&self, watcher: ZonesWatcher);
}

#[cfg(test)]
mod tests {
    mod positive {
        use std::sync::Arc;

        use super::super::*;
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
                }]
            }

            fn source(&self, _: &ZoneKey) -> Option<Arc<dyn FolderSource>> {
                Some(Arc::new(NoSource))
            }

            fn watch(&self, watcher: ZonesWatcher) {
                watcher();
            }
        }

        #[test]
        fn zone_kinds_order_startup_disk_first() {
            let mut kinds = [ZoneKind::Remote, ZoneKind::Volume, ZoneKind::Phone, ZoneKind::StartupDisk];
            kinds.sort();
            assert_eq!(kinds, [ZoneKind::StartupDisk, ZoneKind::Volume, ZoneKind::Phone, ZoneKind::Remote]);
        }

        #[test]
        fn zone_view_serializes_camel_case() {
            let view = ZoneView {
                id: ZoneId::new(1),
                kind: ZoneKind::StartupDisk,
                name: "Disk".to_owned(),
                space: Some(Space { free: ByteSize::new(2), total: ByteSize::new(5) }),
            };
            assert_eq!(
                serde_json::to_string(&view).unwrap(),
                r#"{"id":1,"kind":"startup-disk","name":"Disk","space":{"free":2,"total":5}}"#
            );
        }

        #[test]
        fn zones_is_object_safe() {
            let zones: Arc<dyn Zones> = Arc::new(OneZone);
            let key = zones.list().remove(0).key;
            assert!(zones.source(&key).is_some());
        }
    }
}
