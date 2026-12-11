//! What the UI draws for a panel and where the cursor can go.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::entry::EntryKind;
use crate::ids::{EntryId, ZoneId};
use crate::location::PathView;
use crate::size::Timestamp;
use crate::size_view::SizeView;
use crate::text::Text;
use crate::zone::Space;

/// One row of a panel; `size` says what is known of the size, `extension` for anything but a file with one, `modified`
/// when the source does not know the date.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EntryView {
    /// The entry's session id.
    pub id: EntryId,
    /// The entry's name.
    pub name: String,
    /// What the entry is.
    pub kind: EntryKind,
    /// What is known of the size: a file's or a link's bytes, a folder's once sized.
    pub size: SizeView,
    /// The part of a file's name after its last dot, if it has one.
    pub extension: Option<String>,
    /// The last change, if known.
    pub modified: Option<Timestamp>,
    /// Whether the entry is hidden.
    pub hidden: bool,
    /// Whether the entry is selected.
    pub selected: bool,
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

/// The rows of a panel the UI shows: `entries` are the rows `first..first + entries.len()` of the listing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RowWindow {
    /// The index of the first row sent.
    pub first: u32,
    /// The rows, in the panel's order.
    pub entries: Vec<EntryView>,
}

/// The entry under the cursor and its row's index in the listing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CursorAt {
    /// The entry under the cursor.
    pub entry: EntryId,
    /// Its row's index in the listing.
    pub index: u32,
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
    /// How many rows the listing has.
    pub total: u32,
    /// The rows the UI shows: a window of the listing, in the panel's order.
    pub rows: RowWindow,
    /// The entry under the cursor and its index.
    pub cursor: Option<CursorAt>,
    /// How many entries are selected.
    pub selected: u32,
    /// The panel's order.
    pub sort: Sort,
    /// How far the listing has come.
    pub listing: ListingState,
    /// The status line: the counts, "Loading…", or why a listing failed.
    pub status: Text,
}

/// Where the cursor goes.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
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
    /// One window up, less one row.
    PageUp,
    /// One window down, less one row.
    PageDown,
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
        use crate::size::ByteSize;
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
            assert_eq!(serde_json::from_str::<CursorMove>(r#"{ "kind": "page-down" }"#).unwrap(), CursorMove::PageDown);
        }

        #[test]
        fn entry_view_serializes_the_new_fields_camel_case() {
            let view = EntryView {
                id: EntryId::new(2),
                name: "a.txt".to_owned(),
                kind: EntryKind::File,
                size: SizeView::Bytes { bytes: ByteSize::new(7) },
                extension: Some("txt".to_owned()),
                modified: Some(Timestamp::from_secs(5)),
                hidden: true,
                selected: false,
            };
            let json = serde_json::to_value(&view).unwrap();
            assert_eq!(json["size"], serde_json::json!({"kind":"bytes","bytes":7}));
            assert_eq!(json["extension"], "txt");
            assert_eq!(json["modified"], 5);
            assert_eq!(json["hidden"], true);
            assert_eq!(json["selected"], false);
        }

        #[test]
        fn panel_view_serializes_rows_and_cursor_camel_case() {
            let view = PanelView {
                zone: ZoneId::new(1),
                space: None,
                folder: PathView { segments: vec!["Users".to_owned()], start: crate::PathStart::ZoneRoot },
                total: 9,
                rows: RowWindow {
                    first: 4,
                    entries: vec![EntryView {
                        id: EntryId::new(2),
                        name: "a.txt".to_owned(),
                        kind: EntryKind::File,
                        size: SizeView::Bytes { bytes: ByteSize::new(10) },
                        extension: Some("txt".to_owned()),
                        modified: Some(Timestamp::from_secs(86_400)),
                        hidden: true,
                        selected: true,
                    }],
                },
                cursor: Some(CursorAt { entry: EntryId::new(2), index: 4 }),
                selected: 1,
                sort: Sort::default(),
                listing: ListingState::Ready,
                status: Text::new(TextKey::new("core.panel.status").unwrap()),
            };
            let json = serde_json::to_value(&view).unwrap();
            assert_eq!(json["zone"], 1);
            assert_eq!(json["space"], serde_json::Value::Null);
            assert_eq!(json["folder"]["segments"][0], "Users");
            assert_eq!(json["total"], 9);
            assert_eq!(json["rows"]["first"], 4);
            assert_eq!(json["rows"]["entries"][0]["kind"], "file");
            assert_eq!(json["rows"]["entries"][0]["size"]["bytes"], 10);
            assert_eq!(json["rows"]["entries"][0]["size"]["kind"], "bytes");
            assert_eq!(json["cursor"]["entry"], 2);
            assert_eq!(json["cursor"]["index"], 4);
            assert_eq!(json["selected"], 1);
            assert_eq!(json["sort"]["direction"], "ascending");
            assert_eq!(json["listing"], "ready");
            assert_eq!(json["status"]["key"], "core.panel.status");
        }
    }
}
