//! A folder inside a zone.

use std::path::PathBuf;

use serde::Serialize;
use ts_rs::TS;

use crate::ids::ZoneId;

/// A folder inside a zone, in the zone's own terms (for the local disk, an absolute path).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Location {
    /// The zone the folder is in.
    pub zone: ZoneId,
    /// The folder's path in the zone.
    pub path: PathBuf,
}

/// A folder as the UI shows it: the names from the zone's root down to it; empty at the root.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PathView {
    /// The folder names from the zone's root down.
    pub segments: Vec<String>,
}
