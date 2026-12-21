//! The disks of the Mac and the volumes on them, as a port without IO, and the rule of what a volume is on.

use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::cancel::CancelToken;
use crate::text::{Text, TextArg};
use crate::texts::{self, core_text};
use crate::zone::Space;

/// What a volume is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum VolumeKind {
    /// Another partition of the Mac's own disk.
    Internal,
    /// A disk outside the Mac.
    External,
    /// A USB stick, a memory card.
    Removable,
    /// A share of a server, mounted by the system.
    Network,
    /// A disk image.
    DiskImage,
}

impl VolumeKind {
    /// The kind in words: `core.volume.<kind>`.
    pub fn text(self) -> Text {
        core_text(match self {
            Self::Internal => texts::VOLUME_INTERNAL,
            Self::External => texts::VOLUME_EXTERNAL,
            Self::Removable => texts::VOLUME_REMOVABLE,
            Self::Network => texts::VOLUME_NETWORK,
            Self::DiskImage => texts::VOLUME_DISK_IMAGE,
        })
    }

    /// What a mounted volume of this kind can be asked. An internal one nothing: the system may want an administrator's
    /// password for it, which the app never asks for.
    pub fn acts(self) -> &'static [ZoneAct] {
        match self {
            Self::Internal => &[],
            Self::Network => &[ZoneAct::Eject],
            Self::External | Self::Removable | Self::DiskImage => &[ZoneAct::Eject, ZoneAct::Unmount],
        }
    }
}

/// What can be done to a zone as a whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum ZoneAct {
    /// Every volume of its disk unmounted, the disk let go; of a network volume, its unmount.
    Eject,
    /// This volume alone; the disk stays.
    Unmount,
    /// A volume of a connected disk, mounted again.
    Mount,
}

impl ZoneAct {
    /// The act in words, as a menu item's title: `core.zone-act.<act>`.
    pub fn title(self) -> Text {
        core_text(match self {
            Self::Eject => texts::ZONE_ACT_EJECT,
            Self::Unmount => texts::ZONE_ACT_UNMOUNT,
            Self::Mount => texts::ZONE_ACT_MOUNT,
        })
    }
}

/// What the system says of a disk; `None` where it says nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiskDescription {
    /// The volume's name.
    pub label: Option<String>,
    /// Whether the volume is a server's.
    pub network: bool,
    /// Whether the medium can be taken out of its device.
    pub removable: Option<bool>,
    /// Whether the system can put the medium out.
    pub ejectable: Option<bool>,
    /// Whether the device is inside the Mac.
    pub internal: Option<bool>,
    /// What connects the device, in the system's word (`USB`).
    pub protocol: Option<String>,
    /// The device's model.
    pub model: Option<String>,
}

impl DiskDescription {
    /// What the volume is on, by the first rule that holds: a network volume; a disk image; a removable one, before the
    /// next rule as a card in the Mac's own reader is on an internal device; an internal one; else an external one.
    pub fn kind(&self) -> VolumeKind {
        let connected_by = |protocol| self.protocol.as_deref() == Some(protocol);
        if self.network {
            VolumeKind::Network
        } else if connected_by("Virtual Interface") || self.model.as_deref() == Some("Disk Image") {
            VolumeKind::DiskImage
        } else if self.removable == Some(true) || self.ejectable == Some(true) || connected_by("Secure Digital") {
            VolumeKind::Removable
        } else if self.internal == Some(true) {
            VolumeKind::Internal
        } else {
            VolumeKind::External
        }
    }
}

/// The system's short name of a volume (`disk4s1`), or a network volume's mount point. In memory only.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DiskId(String);

impl DiskId {
    /// Wraps the name the system gave.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// The name the system gave.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The short name; `[disk]` for a mount point, which holds the name of a share.
impl fmt::Debug for DiskId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(if self.0.starts_with('/') { "[disk]" } else { &self.0 })
    }
}

/// One volume, mounted or not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskInfo {
    /// The volume, for as long as its disk is connected.
    pub id: DiskId,
    /// The same for the volumes of one physical disk (an APFS volume's too); an eject takes them all.
    pub device: String,
    /// The name to show.
    pub label: String,
    /// What it is on.
    pub kind: VolumeKind,
    /// Where it is mounted; `None` for one that is not.
    pub root: Option<PathBuf>,
    /// Another number at each mount, so a path mounted anew is another place.
    pub epoch: u64,
    /// Whether it refuses writes.
    pub read_only: bool,
    /// The disk the system starts from.
    pub startup: bool,
    /// The volume's UUID as macOS gives it (upper-case, with dashes); `None` for the startup disk and a volume that
    /// has none (some network volumes, a FAT stick without a serial) or whose description is not in yet.
    pub uuid: Option<String>,
}

/// Called after the list of the disks changed.
pub type DisksWatcher = Box<dyn Fn() + Send + Sync>;

/// The volumes of this Mac.
pub trait Disks: Send + Sync {
    /// The volumes known now, from memory; never waits for a disk. The startup disk is always there.
    fn list(&self) -> Vec<DiskInfo>;

    /// Called after the list changed, with no lock held; replaces an earlier one.
    fn watch(&self, watcher: DisksWatcher);

    /// The `epoch` of the listed volume whose file system has the device number `device` (`st_dev`), from memory;
    /// never waits for a disk. `None` where none listed has it, and where the device numbers are not known.
    fn epoch_of(&self, device: u64) -> Option<u64> {
        let _ = device;
        None
    }

    /// Waits for the system's answer, at most 60 s, the token looked at every 250 ms. Never forces.
    fn act(&self, disk: &DiskId, act: ZoneAct, cancel: &CancelToken) -> Result<(), DiskError>;

    /// `act`, once `judge` let the list the act resolves `disk` on through; its error, else. Each kind of disks says
    /// which list that is: the one it acts by, never a second read after the judge.
    fn act_if(&self, disk: &DiskId, act: ZoneAct, cancel: &CancelToken, judge: &DiskJudge<'_>)
    -> Result<(), DiskError>;
}

/// What a guard says of an act, on the list the act goes by.
pub type DiskJudge<'a> = dyn Fn(&[DiskInfo]) -> Result<(), DiskError> + 'a;

/// What the zones ask of the system about a volume: its space. In the core, as the tests' fakes know only the core.
pub trait SpaceProbe: Send + Sync {
    /// The free and total space of the volume mounted at `root`; `None` when it cannot be read. May wait for the disk.
    fn space(&self, root: &Path) -> Option<Space>;
}

/// Why an act on a disk did not happen.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DiskError {
    /// Something on it is open.
    #[error("something on the disk is in use")]
    InUse {
        /// The program that holds it, when the system names it.
        program: Option<String>,
    },
    /// The system refused.
    #[error("the system refused")]
    Refused {
        /// The system's own words.
        detail: String,
    },
    /// No answer within the limit; the system may still do it.
    #[error("the system did not answer in time")]
    NoAnswer,
    /// The user stopped the wait.
    #[error("the wait was stopped")]
    Cancelled,
    /// The disk is not there any more.
    #[error("the disk is not there any more")]
    Gone,
    /// The act is not one for this disk.
    #[error("this cannot be done to the disk")]
    Unsupported,
    /// This build does not do it to that disk.
    #[error("a development build does not do this to the disk")]
    Development,
}

impl DiskError {
    /// Why `act` on the zone named `zone` did not happen, in the core's words.
    pub fn text(&self, zone: &str, act: ZoneAct) -> Text {
        let (key, more) = match (self, act) {
            (Self::InUse { .. }, ZoneAct::Mount) => (texts::DISK_BUSY, None),
            (Self::InUse { program: None }, ZoneAct::Eject) => (texts::DISK_IN_USE, None),
            (Self::InUse { program: Some(program) }, ZoneAct::Eject) => {
                (texts::DISK_IN_USE_BY, Some(("program", program)))
            }
            (Self::InUse { program: None }, ZoneAct::Unmount) => (texts::DISK_NOT_UNMOUNTED, None),
            (Self::InUse { program: Some(program) }, ZoneAct::Unmount) => {
                (texts::DISK_NOT_UNMOUNTED_BY, Some(("program", program)))
            }
            (Self::Refused { detail }, _) => (texts::DISK_REFUSED, Some(("detail", detail))),
            (Self::NoAnswer | Self::Cancelled, _) => (texts::DISK_NO_ANSWER, None),
            (Self::Gone, _) => (texts::DISK_GONE, None),
            (Self::Development, _) => (texts::DISK_DEVELOPMENT, None),
            (Self::Unsupported, _) => (texts::ERROR_ZONE_ACT_NOT_OFFERED, None),
        };
        let text = core_text(key).with("zone", TextArg::Text(zone.to_owned()));
        match more {
            Some((name, value)) => text.with(name, TextArg::Text(value.clone())),
            None => text,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DiskDescription;

    fn connected_by(protocol: &str) -> DiskDescription {
        DiskDescription { protocol: Some(protocol.to_owned()), ..DiskDescription::default() }
    }

    mod negative {
        use super::super::{DiskDescription, DiskError, DiskId, VolumeKind, ZoneAct};
        use crate::text::TextArg;

        #[test]
        fn an_internal_volume_offers_no_act() {
            assert_eq!(VolumeKind::Internal.acts(), []);
        }

        #[test]
        fn a_disk_the_system_says_nothing_of_is_external() {
            assert_eq!(DiskDescription::default().kind(), VolumeKind::External);
            let said_no = DiskDescription {
                removable: Some(false),
                ejectable: Some(false),
                internal: Some(false),
                ..super::connected_by("USB")
            };
            assert_eq!(said_no.kind(), VolumeKind::External);
        }

        #[test]
        fn an_act_that_is_cancelled_or_unanswered_says_not_to_unplug() {
            for error in [DiskError::NoAnswer, DiskError::Cancelled] {
                for act in [ZoneAct::Eject, ZoneAct::Unmount, ZoneAct::Mount] {
                    let text = error.text("CARD", act);

                    assert_eq!(text.key().as_str(), "core.disk.no-answer", "{error:?} {act:?}");
                    assert_eq!(text.args().get("zone"), Some(&TextArg::Text("CARD".to_owned())));
                }
            }
        }

        #[test]
        fn a_busy_mount_never_says_ejected() {
            for program in [None, Some("Preview".to_owned())] {
                let text = DiskError::InUse { program }.text("CARD", ZoneAct::Mount);

                assert_eq!(text.key().as_str(), "core.disk.busy");
                assert_eq!(text.args().len(), 1);
            }
        }

        #[test]
        fn a_mount_point_is_not_in_the_debug_text_of_an_id() {
            assert_eq!(format!("{:?}", DiskId::new("/Volumes/secret")), "[disk]");
            assert_eq!(format!("{:?}", DiskId::new("disk4s1")), "disk4s1");
        }
    }

    mod positive {
        use super::super::{DiskDescription, DiskError, VolumeKind, ZoneAct};
        use super::connected_by;
        use crate::text::TextArg;

        #[test]
        fn every_error_names_the_zone() {
            let in_use = |program: Option<&str>| DiskError::InUse { program: program.map(str::to_owned) };
            let refused = DiskError::Refused { detail: "No way.".to_owned() };
            let by = Some(("program", "Preview"));
            let rows = [
                (in_use(None), ZoneAct::Eject, "core.disk.in-use", None),
                (in_use(Some("Preview")), ZoneAct::Eject, "core.disk.in-use-by", by),
                (in_use(None), ZoneAct::Unmount, "core.disk.not-unmounted", None),
                (in_use(Some("Preview")), ZoneAct::Unmount, "core.disk.not-unmounted-by", by),
                (in_use(None), ZoneAct::Mount, "core.disk.busy", None),
                (refused, ZoneAct::Eject, "core.disk.refused", Some(("detail", "No way."))),
                (DiskError::NoAnswer, ZoneAct::Unmount, "core.disk.no-answer", None),
                (DiskError::Cancelled, ZoneAct::Eject, "core.disk.no-answer", None),
                (DiskError::Gone, ZoneAct::Mount, "core.disk.gone", None),
                (DiskError::Development, ZoneAct::Eject, "core.disk.development", None),
                (DiskError::Unsupported, ZoneAct::Unmount, "core.error.zone-act-not-offered", None),
                (DiskError::Unsupported, ZoneAct::Mount, "core.error.zone-act-not-offered", None),
            ];
            for (error, act, key, more) in rows {
                let text = error.text("CARD", act);

                assert_eq!(text.key().as_str(), key, "{error:?} {act:?}");
                let mut args = vec![("zone", "CARD")];
                args.extend(more);
                args.sort_unstable();
                let actual: Vec<(&str, TextArg)> =
                    text.args().iter().map(|(name, value)| (name.as_str(), value.clone())).collect();
                let expected: Vec<(&str, TextArg)> =
                    args.into_iter().map(|(name, value)| (name, TextArg::Text(value.to_owned()))).collect();
                assert_eq!(actual, expected, "{error:?} {act:?}");
            }
        }

        #[test]
        fn each_kind_has_its_text_and_its_acts() {
            let both: &[ZoneAct] = &[ZoneAct::Eject, ZoneAct::Unmount];
            let kinds: [(VolumeKind, &str, &[ZoneAct]); 5] = [
                (VolumeKind::Internal, "internal", &[]),
                (VolumeKind::External, "external", both),
                (VolumeKind::Removable, "removable", both),
                (VolumeKind::Network, "network", &[ZoneAct::Eject]),
                (VolumeKind::DiskImage, "disk-image", both),
            ];
            for (kind, name, acts) in kinds {
                assert_eq!(kind.text().key().as_str(), format!("core.volume.{name}"));
                assert_eq!(serde_json::to_string(&kind).unwrap(), format!("\"{name}\""));
                assert_eq!(kind.acts(), acts, "{kind:?}");
            }
        }

        #[test]
        fn zone_acts_are_kebab_case() {
            for (act, wire) in [(ZoneAct::Eject, "eject"), (ZoneAct::Unmount, "unmount"), (ZoneAct::Mount, "mount")] {
                assert_eq!(serde_json::to_string(&act).unwrap(), format!("\"{wire}\""));
                assert_eq!(serde_json::from_str::<ZoneAct>(&format!("\"{wire}\"")).unwrap(), act);
            }
        }

        #[test]
        fn a_network_volume_is_network_whatever_else_is_said() {
            let share = DiskDescription {
                network: true,
                removable: Some(true),
                internal: Some(true),
                ..connected_by("Virtual Interface")
            };
            assert_eq!(share.kind(), VolumeKind::Network);
        }

        #[test]
        fn an_image_is_known_by_its_protocol_or_its_model() {
            let by_protocol = DiskDescription { removable: Some(true), ..connected_by("Virtual Interface") };
            let by_model = DiskDescription {
                model: Some("Disk Image".to_owned()),
                ejectable: Some(true),
                ..DiskDescription::default()
            };
            assert_eq!(by_protocol.kind(), VolumeKind::DiskImage);
            assert_eq!(by_model.kind(), VolumeKind::DiskImage);
        }

        #[test]
        fn a_card_in_the_macs_own_reader_is_removable() {
            let card = DiskDescription { internal: Some(true), ..connected_by("Secure Digital") };
            assert_eq!(card.kind(), VolumeKind::Removable);
        }

        #[test]
        fn a_removable_or_ejectable_disk_is_removable() {
            let removable = DiskDescription { removable: Some(true), ..connected_by("USB") };
            let ejectable = DiskDescription { ejectable: Some(true), ..connected_by("USB") };
            assert_eq!(removable.kind(), VolumeKind::Removable);
            assert_eq!(ejectable.kind(), VolumeKind::Removable);
        }

        #[test]
        fn another_disk_inside_the_mac_is_internal() {
            let inside = DiskDescription {
                removable: Some(false),
                ejectable: Some(false),
                internal: Some(true),
                ..connected_by("PCI-Express")
            };
            assert_eq!(inside.kind(), VolumeKind::Internal);
        }
    }
}
