//! What the UI draws for a panel and where the cursor can go.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::entry::EntryKind;
use crate::ids::{EntryId, ZoneId};
use crate::location::PathView;
use crate::size::ByteSize;
use crate::text::Text;
use crate::zone::Space;

/// One row of a panel; `size` is `None` for a folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EntryView {
    /// The entry's session id.
    pub id: EntryId,
    /// The entry's name.
    pub name: String,
    /// What the entry is.
    pub kind: EntryKind,
    /// The size, `None` for a folder.
    pub size: Option<ByteSize>,
}

/// What a panel is ordered by. Only the name exists until plan 007 adds the others.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum SortKey {
    /// By name.
    #[default]
    Name,
}

/// Which way a panel is ordered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum SortDirection {
    /// Smallest first.
    #[default]
    Ascending,
    /// Largest first.
    Descending,
}

/// The panel's order; by name, ascending, unless the user chose otherwise.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Sort {
    /// What the panel is ordered by.
    pub key: SortKey,
    /// Which way.
    pub direction: SortDirection,
}

/// How far the panel's listing has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum ListingState {
    /// The folder is being read.
    Loading,
    /// The listing is complete.
    Ready,
    /// The folder could not be read; `status` says why.
    Failed,
}

/// Everything a theme needs to draw a panel; the core owns all of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PanelView {
    /// The zone the panel shows.
    pub zone: ZoneId,
    /// The zone's free and total space, when known.
    pub space: Option<Space>,
    /// The folder the panel shows.
    pub folder: PathView,
    /// The rows, in the panel's order.
    pub entries: Vec<EntryView>,
    /// The entry under the cursor.
    pub cursor: Option<EntryId>,
    /// The selected entries, in listing order.
    pub selected: Vec<EntryId>,
    /// The panel's order.
    pub sort: Sort,
    /// How far the listing has come.
    pub listing: ListingState,
    /// The status line: the counts, "Loading…", or why a listing failed.
    pub status: Text,
}

/// Where the cursor goes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum CursorMove {
    /// To a given entry.
    To {
        /// The entry to go to.
        entry: EntryId,
    },
    /// One row down.
    Next,
    /// One row up.
    Previous,
    /// To the first row.
    First,
    /// To the last row.
    Last,
}

#[cfg(test)]
mod tests {
    mod negative {
        use super::super::*;

        #[test]
        fn cursor_move_to_needs_an_entry() {
            assert!(serde_json::from_str::<CursorMove>(r#"{ "kind": "to" }"#).is_err());
        }
    }

    mod positive {
        use super::super::*;
        use crate::ids::EntryId;
        use crate::text::TextKey;

        #[test]
        fn the_default_sort_is_by_name_ascending() {
            let sort = Sort::default();
            assert_eq!(sort.key, SortKey::Name);
            assert_eq!(sort.direction, SortDirection::Ascending);
        }

        #[test]
        fn cursor_move_deserializes_internally_tagged() {
            let go: CursorMove = serde_json::from_str(r#"{ "kind": "to", "entry": 4 }"#).unwrap();
            assert_eq!(go, CursorMove::To { entry: EntryId::new(4) });
            assert_eq!(serde_json::from_str::<CursorMove>(r#"{ "kind": "first" }"#).unwrap(), CursorMove::First);
        }

        #[test]
        fn panel_view_serializes_camel_case() {
            let view = PanelView {
                zone: ZoneId::new(1),
                space: None,
                folder: PathView { segments: vec!["Users".to_owned()] },
                entries: vec![EntryView {
                    id: EntryId::new(2),
                    name: "a.txt".to_owned(),
                    kind: EntryKind::File,
                    size: Some(ByteSize::new(10)),
                }],
                cursor: Some(EntryId::new(2)),
                selected: vec![],
                sort: Sort::default(),
                listing: ListingState::Ready,
                status: Text::new(TextKey::new("core.panel.status").unwrap()),
            };
            let json = serde_json::to_value(&view).unwrap();
            assert_eq!(json["zone"], 1);
            assert_eq!(json["space"], serde_json::Value::Null);
            assert_eq!(json["folder"]["segments"][0], "Users");
            assert_eq!(json["entries"][0]["kind"], "file");
            assert_eq!(json["entries"][0]["size"], 10);
            assert_eq!(json["cursor"], 2);
            assert_eq!(json["sort"]["direction"], "ascending");
            assert_eq!(json["listing"], "ready");
            assert_eq!(json["status"]["key"], "core.panel.status");
        }
    }
}
