//! The disks of a case: simulated by the runner, whose roots are folders of the sandbox's `home`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A volume the runner simulates. Its root is a folder of the sandbox's `home`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct DiskSpec {
    /// Its label. Two may have one.
    pub name: String,
    /// What it is on.
    pub kind: DiskKind,
    /// Below `home`; left out for one that is not mounted at the start.
    pub root: Option<String>,
    /// The same for the volumes of one disk; a disk of its own when left out.
    pub device: Option<String>,
    /// Whether it refuses writes.
    #[serde(default)]
    pub read_only: bool,
    /// 1 000 000 000 free of 2 000 000 000 when left out.
    pub space: Option<SpaceSpec>,
    /// What the system answers to an act, each once.
    #[serde(default)]
    pub refuses: BTreeMap<DiskAct, DiskRefusal>,
}

/// What a volume is on, `VolumeKind`'s five in its words on the wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DiskKind {
    /// Another partition of the Mac's own disk.
    Internal,
    /// A disk outside the Mac.
    External,
    /// A USB stick, a memory card.
    Removable,
    /// A share of a server.
    Network,
    /// A disk image.
    DiskImage,
}

/// What can be done to a zone as a whole, `ZoneAct`'s three.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DiskAct {
    /// The disk is let go, every volume of it.
    Eject,
    /// This volume alone.
    Unmount,
    /// A volume that is not mounted, mounted again.
    Mount,
}

/// What the system answers to an act: `in-use-by` names a program, `refused` says a reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DiskRefusal {
    /// Something on the disk is open.
    InUse,
    /// A program holds the disk, and the system names it.
    InUseBy,
    /// The system refuses, and says why.
    Refused,
    /// The system does not answer in time.
    NoAnswer,
}

/// The bytes free and in all.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct SpaceSpec {
    /// Free bytes, at most `total`.
    pub free: u64,
    /// All bytes.
    pub total: u64,
}

impl DiskSpec {
    /// The name of its zone: the label, or the last part of the root where a mounted disk of `all` has the same.
    pub fn zone_in(&self, all: &[DiskSpec]) -> String {
        let shared =
            self.root.is_some() && all.iter().filter(|disk| disk.root.is_some() && disk.name == self.name).count() > 1;
        match self.last_part() {
            Some(last) if shared => last.to_owned(),
            _ => self.name.clone(),
        }
    }

    /// The last part of its root.
    pub(crate) fn last_part(&self) -> Option<&str> {
        self.root.as_deref().map(|root| root.rsplit_once('/').map_or(root, |(_, last)| last))
    }

    /// Whether a step may name the zone `zone`.
    pub(crate) fn shows(&self, zone: &str, all: &[DiskSpec]) -> bool {
        self.zone_in(all) == zone
    }
}
