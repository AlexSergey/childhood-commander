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

/// A folder as the UI shows it: the names from the zone's root down to it (empty at the root), and where the path
/// the UI draws starts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PathView {
    /// The folder names from the zone's root down.
    pub segments: Vec<String>,
    /// Where the path the UI draws starts.
    pub start: PathStart,
}

/// Where a folder's path starts: at the home folder when the folder is the home folder or below it on the startup
/// disk, otherwise at the zone's root.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum PathStart {
    /// The zone's name first, then every segment; the segment at index `i` is `i + 1` folders below the root.
    #[default]
    ZoneRoot,
    /// The home folder first (the segment at index `depth - 1`), then the segments after it; the folders above the
    /// home folder are not drawn.
    Home {
        /// How many folders the home folder is below the zone's root; at least 1.
        depth: u32,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    mod negative {
        use super::*;

        #[test]
        fn a_path_starts_at_the_zone_root_unless_told() {
            let json = serde_json::to_value(PathView::default()).unwrap();
            assert_eq!(json["start"], serde_json::json!({ "kind": "zone-root" }));
            assert_eq!(json["segments"], serde_json::json!([]));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_path_from_home_carries_the_home_depth() {
            let view =
                PathView { segments: vec!["Users".to_owned(), "me".to_owned()], start: PathStart::Home { depth: 2 } };
            let json = serde_json::to_value(view).unwrap();
            assert_eq!(json["start"], serde_json::json!({ "kind": "home", "depth": 2 }));
            assert_eq!(json["segments"][1], "me");
        }
    }
}
