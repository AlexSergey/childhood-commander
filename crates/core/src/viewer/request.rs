//! What the viewer is asked for.

use std::fmt;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{PanelId, ViewerId};

/// A way to show a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum ViewerMode {
    /// A picture.
    Image,
    /// A Markdown document, rendered.
    Markdown,
    /// A web page, rendered.
    Html,
    /// Rows and columns.
    Table,
    /// Nested values.
    Tree,
    /// The text as it is.
    Text,
    /// The bytes as they are.
    Hex,
    /// What the system says of the file.
    Info,
}

/// A way through the pictures of a folder.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum BrowseStep {
    /// The one after.
    #[default]
    Next,
    /// The one before.
    Previous,
}

/// A place in a text, in bytes, in a table or in a tree. One of another kind than the mode has changes nothing: a table
/// and a tree have neither an `Offset` nor a `Line`, and they alone have a `Row`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum ViewerPlace {
    /// The first row.
    #[default]
    Start,
    /// The last row.
    End,
    /// The row that holds a byte of the file; the last one past the end.
    Offset {
        /// The byte.
        #[ts(type = "number")]
        offset: u64,
    },
    /// The start of a line; the last row past the last line.
    Line {
        /// The line, from 1.
        #[ts(type = "number")]
        line: u64,
    },
    /// The row at a part of the file.
    Fraction {
        /// The part, of 10 000; from there on it is `End`.
        of: u16,
    },
    /// A row of a table or of a tree; the last one past the end.
    Row {
        /// Its place in the order shown, from 0.
        row: u32,
    },
}

/// A place in the text shown: the row's offset and the UTF-16 units before it in the row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TextPoint {
    /// Where the row starts in the file.
    #[ts(type = "number")]
    pub offset: u64,
    /// The UTF-16 units before the place in its row.
    pub column: u32,
}

/// What is copied.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum CopyWhat {
    /// All that the mode shows.
    All,
    /// The text between two places, in either order.
    Text {
        /// The one place.
        from: TextPoint,
        /// The other one.
        to: TextPoint,
    },
    /// The bytes between two offsets of the file, in either order; the second one is not copied.
    Bytes {
        /// The one offset.
        #[ts(type = "number")]
        from: u64,
        /// The other one; past the end of the file it is its end.
        #[ts(type = "number")]
        to: u64,
        /// Whether they are copied as the text they are; as pairs of hex digits otherwise.
        as_text: bool,
    },
    /// A whole cell of a table, also one that was sent cut.
    Cell {
        /// The number of its row in the file, `TableRow::row`.
        row: u32,
        /// Its column.
        column: u32,
    },
    /// The whole cells of a row of a table, with a tab between two; a tab or a line end inside a cell is a space.
    Row {
        /// Its number in the file, `TableRow::row`.
        row: u32,
    },
    /// The value of a node of a tree, as the file has it, with all that is in it, folded or not.
    Node {
        /// The node, `TreeRow::node`.
        node: u32,
    },
}

/// How the text of a search is meant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum FindHow {
    /// As it is written.
    Text,
    /// As a regular expression; in the hex mode as `Text`.
    Regex,
    /// As pairs of hex digits, with or without spaces between them; in the text mode as `Text`.
    Bytes,
}

/// What is searched for.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FindQuery {
    /// The text or the regular expression.
    pub text: String,
    /// How it is meant.
    pub how: FindHow,
    /// Whether a capital letter is another one than the small one.
    pub match_case: bool,
    /// Whether it is found only where no word goes on beside it.
    pub whole_words: bool,
}

/// Prints the length of the text, never the text.
impl fmt::Debug for FindQuery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FindQuery")
            .field("text", &self.text.len())
            .field("how", &self.how)
            .field("match_case", &self.match_case)
            .field("whole_words", &self.whole_words)
            .finish()
    }
}

/// What `viewer` does.
#[derive(Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum ViewerRequest {
    /// Shows what the cursor of `panel` is on, in place of what is shown: `NothingToView` for no row or the parent row.
    /// A disk that does not answer refuses nothing: the file waits at `Opening`, then its body is `Failed`.
    Open {
        /// The panel whose cursor names the file.
        panel: PanelId,
    },
    /// Shows the file in another of its modes; the one shown changes nothing. `UnknownViewer` for a mode the file does
    /// not have.
    SetMode {
        /// The viewer.
        viewer: ViewerId,
        /// The mode, one of its `modes`.
        mode: ViewerMode,
    },
    /// Shows the rows about a place of a text. In a mode without rows nothing happens. A line that is not counted yet
    /// is shown once it is, unless another place is asked for before.
    Show {
        /// The viewer.
        viewer: ViewerId,
        /// The place.
        at: ViewerPlace,
        /// How many rows before the one at the place are wished for.
        before: u32,
        /// Whether they only fill the view, which the user did not move: a line that is waited for stays waited for.
        fills: bool,
        /// The number of the request, of its sender's own: each `Show`, `GoTo`, `Find`, `SortTable` and `Fold`
        /// has a higher one than those before. `TextBody::answers` says it back. One that a newer one overtook on its
        /// way changes nothing.
        asked: u32,
    },
    /// Sorts the table by a column: ascending, at the second time descending, at the third in the order of the file. It
    /// goes to the first row. In a mode without a table nothing happens. `UnknownViewer` for a column that is not
    /// there.
    SortTable {
        /// The viewer.
        viewer: ViewerId,
        /// The column, from 0.
        column: u32,
        /// The number of the request, as of `Show`: `TableBody::gone` says it once the order is shown.
        asked: u32,
    },
    /// Opens a branch of the tree or folds it; the rows stay where they are, and it ends a search under way. In a mode
    /// without a tree nothing happens. `UnknownViewer` for a node that is not there or has no children.
    Fold {
        /// The viewer.
        viewer: ViewerId,
        /// The branch, `TreeRow::node`.
        node: u32,
        /// Whether its children are to be shown.
        open: bool,
        /// The number of the request, as of `Show`: `TreeBody::answers` says it once the rows show it.
        asked: u32,
    },
    /// Reads the text in another encoding, about the same place. A name that is not offered changes nothing.
    SetEncoding {
        /// The viewer.
        viewer: ViewerId,
        /// The encoding, one of `TextBody::encodings`; `None` for the one the file's first bytes tell.
        encoding: Option<String>,
    },
    /// Looks at the same path again and reads it from the start.
    Reload {
        /// The viewer.
        viewer: ViewerId,
    },
    /// Shows the next or the previous picture of the panel's rows, and puts the panel's cursor on it. At an end nothing
    /// happens, unless `core.viewer.around` is on. `UnknownViewer` for a view without `browse`.
    Browse {
        /// The viewer.
        viewer: ViewerId,
        /// Which way.
        step: BrowseStep,
    },
    /// Selects the picture shown in its panel, or takes the selection off it; the cursor stays. `UnknownViewer` for a
    /// view without `browse`, and for a picture the panel does not list.
    Mark {
        /// The viewer.
        viewer: ViewerId,
    },
    /// Finds the next place of `query` in the text shown, or the one before; the same query goes on from the place
    /// found. The answer is `ViewerView::find`. In a mode without rows nothing happens.
    Find {
        /// The viewer.
        viewer: ViewerId,
        /// What is searched for.
        query: FindQuery,
        /// Whether the place before is searched for.
        back: bool,
        /// The number of the request, as of `Show`: `TextBody::gone` says it once the place found is shown.
        asked: u32,
    },
    /// Ends the search, and takes its marks and `ViewerView::find` away.
    EndFind {
        /// The viewer.
        viewer: ViewerId,
    },
    /// Shows the place typed, a line, a part or an offset (`read_place`): `GoToRefused` for what is none, and in a
    /// mode without lines or offsets. A line that is not counted yet is shown once it is, as by `Show`.
    GoTo {
        /// The viewer.
        viewer: ViewerId,
        /// What is typed; never printed.
        text: String,
        /// The number of the request, as of `Show`: `TextBody::gone` says it once the place is shown.
        asked: u32,
    },
    /// Copies a part of the text or of the bytes, or all of it, to the clipboard, as the file has it:
    /// `ViewerView::said` tells what came of it. An empty part, a part of what another mode shows and a mode without
    /// rows change nothing.
    Copy {
        /// The viewer.
        viewer: ViewerId,
        /// What is copied.
        what: CopyWhat,
        /// `TextBody::read`, or that of the bytes, the table or the tree it was selected in: once the file was read
        /// again nothing is copied.
        read: u32,
    },
    /// Follows a link of the document shown: a file of its folder opens in the viewer with a way back, an address of
    /// the web is asked about (`QuestionBody::Address`), and for any other `ViewerView::said` tells that it is not
    /// opened. `UnknownViewer` for a number that is no link of it.
    Follow {
        /// The viewer.
        viewer: ViewerId,
        /// The link, `Inline::Link::link`.
        link: u32,
    },
    /// Shows the file whose link led here, as it was left. Without one nothing happens.
    Back {
        /// The viewer.
        viewer: ViewerId,
    },
    /// Opens the Quick Look panel of macOS on the file shown, in every mode, or shows it in the open one; the panel
    /// goes with the file. `ViewerView::said` tells why it did not: what is gone, a phone's file, a panel that did not
    /// open.
    QuickLook {
        /// The viewer.
        viewer: ViewerId,
    },
    /// Closes the viewer, whatever its thread does. With nothing shown, nothing; the quick view stays.
    Close,
    /// Turns the quick view on, or off when it is on: what the cursor of the active panel is on, drawn over the other
    /// panel (`Snapshot::quick_view`). It follows that cursor, and another active panel ends it. By its `ViewerId` it
    /// takes `SetMode`, `Show`, `SortTable`, `Fold`, `SetEncoding` and `Reload`; any other request with it is
    /// `UnknownViewer`.
    ToggleQuickView,
}

/// Prints what a request names, never what was typed to go to; `FindQuery` keeps its own text.
impl fmt::Debug for ViewerRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open { panel } => f.debug_struct("Open").field("panel", panel).finish(),
            Self::SetMode { viewer, mode } => {
                f.debug_struct("SetMode").field("viewer", viewer).field("mode", mode).finish()
            }
            Self::Show { viewer, at, before, fills, asked } => f
                .debug_struct("Show")
                .field("viewer", viewer)
                .field("at", at)
                .field("before", before)
                .field("fills", fills)
                .field("asked", asked)
                .finish(),
            Self::SortTable { viewer, column, asked } => f
                .debug_struct("SortTable")
                .field("viewer", viewer)
                .field("column", column)
                .field("asked", asked)
                .finish(),
            Self::Fold { viewer, node, open, asked } => f
                .debug_struct("Fold")
                .field("viewer", viewer)
                .field("node", node)
                .field("open", open)
                .field("asked", asked)
                .finish(),
            Self::SetEncoding { viewer, encoding } => {
                f.debug_struct("SetEncoding").field("viewer", viewer).field("encoding", encoding).finish()
            }
            Self::Reload { viewer } => f.debug_struct("Reload").field("viewer", viewer).finish(),
            Self::Browse { viewer, step } => {
                f.debug_struct("Browse").field("viewer", viewer).field("step", step).finish()
            }
            Self::Mark { viewer } => f.debug_struct("Mark").field("viewer", viewer).finish(),
            Self::Find { viewer, query, back, asked } => f
                .debug_struct("Find")
                .field("viewer", viewer)
                .field("query", query)
                .field("back", back)
                .field("asked", asked)
                .finish(),
            Self::EndFind { viewer } => f.debug_struct("EndFind").field("viewer", viewer).finish(),
            Self::GoTo { viewer, text, asked } => {
                f.debug_struct("GoTo").field("viewer", viewer).field("text", &text.len()).field("asked", asked).finish()
            }
            Self::Copy { viewer, what, read } => {
                f.debug_struct("Copy").field("viewer", viewer).field("what", what).field("read", read).finish()
            }
            Self::Follow { viewer, link } => {
                f.debug_struct("Follow").field("viewer", viewer).field("link", link).finish()
            }
            Self::Back { viewer } => f.debug_struct("Back").field("viewer", viewer).finish(),
            Self::QuickLook { viewer } => f.debug_struct("QuickLook").field("viewer", viewer).finish(),
            Self::Close => f.write_str("Close"),
            Self::ToggleQuickView => f.write_str("ToggleQuickView"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    mod negative {
        use super::*;

        #[test]
        fn an_unknown_kind_is_refused() {
            for json in [
                r#"{"kind":"run"}"#,
                r#"{"kind":"open"}"#,
                r#"{"panel":"left"}"#,
                r#"{"kind":"reload"}"#,
                r#"{"kind":"set-mode","viewer":3}"#,
                r#"{"kind":"set-mode","viewer":3,"mode":"film"}"#,
                r#"{"kind":"browse","viewer":3}"#,
                r#"{"kind":"browse","viewer":3,"step":"first"}"#,
                r#"{"kind":"mark"}"#,
                r#"{"kind":"show","viewer":3,"before":0}"#,
                r#"{"kind":"show","viewer":3,"at":{"kind":"start"},"before":0}"#,
                r#"{"kind":"show","viewer":3,"at":{"kind":"start"}}"#,
                r#"{"kind":"show","viewer":3,"at":{"kind":"middle"},"before":0}"#,
                r#"{"kind":"show","viewer":3,"at":{"kind":"offset","offset":-1},"before":0}"#,
                r#"{"kind":"show","viewer":3,"at":{"kind":"fraction","of":65536},"before":0}"#,
                r#"{"kind":"show","viewer":3,"at":{"kind":"line","line":-1},"before":0}"#,
                r#"{"kind":"set-encoding","encoding":"UTF-8"}"#,
                r#"{"kind":"set-encoding","viewer":3,"encoding":8}"#,
                r#"{"kind":"end-find"}"#,
                r#"{"kind":"follow","viewer":3}"#,
                r#"{"kind":"follow","viewer":3,"link":-1}"#,
                r#"{"kind":"follow","viewer":3,"link":"https://ok.example"}"#,
                r#"{"kind":"back"}"#,
                r#"{"kind":"sort-table","viewer":3,"column":2}"#,
                r#"{"kind":"sort-table","viewer":3,"column":-1,"asked":1}"#,
                r#"{"kind":"fold","viewer":3,"node":2,"open":true}"#,
                r#"{"kind":"fold","viewer":3,"node":2,"asked":1}"#,
                r#"{"kind":"copy","viewer":3,"what":{"kind":"node"},"read":1}"#,
                r#"{"kind":"show","viewer":3,"at":{"kind":"row","row":-1},"before":0,"fills":false,"asked":1}"#,
                r#"{"kind":"copy","viewer":3,"what":{"kind":"cell","row":1},"read":1}"#,
                r#"{"kind":"copy","viewer":3}"#,
                r#"{"kind":"copy","what":{"kind":"all"}}"#,
                r#"{"kind":"copy","viewer":3,"what":{"kind":"rows"}}"#,
                r#"{"kind":"copy","viewer":3,"what":{"kind":"text","from":{"offset":0,"column":0}}}"#,
                r#"{"kind":"copy","viewer":3,"what":{"kind":"text","from":{"offset":0,"column":-1},"to":{"offset":0,"column":1}}}"#,
                r#"{"kind":"show","viewer":3,"at":{"kind":"start"},"before":0,"fills":false}"#,
                r#"{"kind":"show","viewer":3,"at":{"kind":"start"},"before":0,"fills":false,"asked":-1}"#,
                r#"{"kind":"go-to","viewer":3,"asked":1}"#,
                r#"{"kind":"go-to","viewer":3,"text":"5"}"#,
                r#"{"kind":"go-to","viewer":3,"text":5,"asked":1}"#,
                r#"{"kind":"find","viewer":3,"back":false,"asked":1}"#,
                r#"{"kind":"find","viewer":3,"back":false,"query":{"text":"a","how":"text","matchCase":false,"wholeWords":false}}"#,
                r#"{"kind":"find","viewer":3,"back":false,"query":{"text":"a","how":"octal","matchCase":false,"wholeWords":false},"asked":1}"#,
                r#"{"kind":"copy","viewer":3,"what":{"kind":"bytes","from":0,"to":3},"read":1}"#,
                r#"{"kind":"copy","viewer":3,"what":{"kind":"bytes","from":-1,"to":3,"asText":true},"read":1}"#,
            ] {
                assert!(serde_json::from_str::<ViewerRequest>(json).is_err(), "{json}");
            }
        }

        #[test]
        fn what_is_typed_to_go_to_is_never_printed() {
            let request = ViewerRequest::GoTo { viewer: ViewerId::new(3), text: "secret".to_owned(), asked: 7 };

            assert_eq!(format!("{request:?}"), "GoTo { viewer: ViewerId(3), text: 6, asked: 7 }");
        }

        #[test]
        fn a_query_is_never_printed() {
            let query =
                FindQuery { text: "secret".to_owned(), how: FindHow::Regex, match_case: true, whole_words: false };
            let request = ViewerRequest::Find { viewer: ViewerId::new(3), query, back: true, asked: 7 };

            assert_eq!(
                format!("{request:?}"),
                "Find { viewer: ViewerId(3), query: FindQuery { text: 6, how: Regex, match_case: true, whole_words: \
                 false }, back: true, asked: 7 }"
            );
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn find_and_end_find_read_their_wire_form() {
            let viewer = ViewerId::new(3);
            for (json, how) in [("text", FindHow::Text), ("regex", FindHow::Regex), ("bytes", FindHow::Bytes)] {
                let json = format!(
                    r#"{{"kind":"find","viewer":3,"back":true,"query":{{"text":"a","how":"{json}","matchCase":true,"wholeWords":false}},"asked":7}}"#
                );
                let query = FindQuery { text: "a".to_owned(), how, match_case: true, whole_words: false };
                let request = ViewerRequest::Find { viewer, query, back: true, asked: 7 };
                assert_eq!(serde_json::from_str::<ViewerRequest>(&json).unwrap(), request);
            }
            let request = serde_json::from_str::<ViewerRequest>(r#"{"kind":"end-find","viewer":3}"#).unwrap();
            assert_eq!(request, ViewerRequest::EndFind { viewer });
        }

        #[test]
        fn toggle_quick_view_is_tagged() {
            let request = serde_json::from_str::<ViewerRequest>(r#"{"kind":"toggle-quick-view"}"#).unwrap();

            assert_eq!(request, ViewerRequest::ToggleQuickView);
        }

        #[test]
        fn quick_look_is_tagged() {
            let request = serde_json::from_str::<ViewerRequest>(r#"{"kind":"quick-look","viewer":7}"#).unwrap();

            assert_eq!(request, ViewerRequest::QuickLook { viewer: ViewerId::new(7) });
        }

        #[test]
        fn follow_and_back_are_tagged() {
            let viewer = ViewerId::new(3);
            let forms = [
                (r#"{"kind":"follow","viewer":3,"link":7}"#, ViewerRequest::Follow { viewer, link: 7 }),
                (r#"{"kind":"back","viewer":3}"#, ViewerRequest::Back { viewer }),
            ];
            for (json, request) in forms {
                assert_eq!(serde_json::from_str::<ViewerRequest>(json).unwrap(), request);
            }
        }

        #[test]
        fn go_to_is_tagged() {
            let request =
                serde_json::from_str::<ViewerRequest>(r#"{"kind":"go-to","viewer":3,"text":"50%","asked":7}"#).unwrap();

            assert_eq!(request, ViewerRequest::GoTo { viewer: ViewerId::new(3), text: "50%".to_owned(), asked: 7 });
        }

        #[test]
        fn sort_table_is_tagged() {
            let json = r#"{"kind":"sort-table","viewer":7,"column":2,"asked":5}"#;

            assert_eq!(
                serde_json::from_str::<ViewerRequest>(json).unwrap(),
                ViewerRequest::SortTable { viewer: ViewerId::new(7), column: 2, asked: 5 }
            );
        }

        #[test]
        fn fold_is_tagged() {
            let json = r#"{"kind":"fold","viewer":7,"node":2,"open":true,"asked":5}"#;

            assert_eq!(
                serde_json::from_str::<ViewerRequest>(json).unwrap(),
                ViewerRequest::Fold { viewer: ViewerId::new(7), node: 2, open: true, asked: 5 }
            );
        }

        #[test]
        fn node_is_tagged() {
            let what = serde_json::from_str::<CopyWhat>(r#"{"kind":"node","node":4}"#).unwrap();

            assert_eq!(what, CopyWhat::Node { node: 4 });
        }

        #[test]
        fn cell_and_row_are_tagged() {
            let forms = [
                (r#"{"kind":"cell","row":4,"column":2}"#, CopyWhat::Cell { row: 4, column: 2 }),
                (r#"{"kind":"row","row":4}"#, CopyWhat::Row { row: 4 }),
            ];
            for (json, what) in forms {
                assert_eq!(serde_json::from_str::<CopyWhat>(json).unwrap(), what);
            }
        }

        #[test]
        fn copy_reads_its_wire_form() {
            let viewer = ViewerId::new(3);
            let from = TextPoint { offset: 5_000_000_000, column: 7 };
            let to = TextPoint { offset: 0, column: 2 };
            let forms = [
                (r#"{"kind":"all"}"#, CopyWhat::All),
                (
                    r#"{"kind":"text","from":{"offset":5000000000,"column":7},"to":{"offset":0,"column":2}}"#,
                    CopyWhat::Text { from, to },
                ),
                (
                    r#"{"kind":"bytes","from":5000000000,"to":7,"asText":true}"#,
                    CopyWhat::Bytes { from: 5_000_000_000, to: 7, as_text: true },
                ),
            ];
            for (json, what) in forms {
                let json = format!(r#"{{"kind":"copy","viewer":3,"what":{json},"read":4}}"#);
                let request = ViewerRequest::Copy { viewer, what, read: 4 };
                assert_eq!(serde_json::from_str::<ViewerRequest>(&json).unwrap(), request);
            }
        }

        #[test]
        fn every_request_reads_its_wire_form() {
            let forms = [
                (r#"{"kind":"open","panel":"right"}"#, ViewerRequest::Open { panel: PanelId::Right }),
                (r#"{"kind":"close"}"#, ViewerRequest::Close),
            ];
            for (json, request) in forms {
                assert_eq!(serde_json::from_str::<ViewerRequest>(json).unwrap(), request);
            }
        }

        #[test]
        fn browse_and_mark_read_their_wire_form() {
            let viewer = ViewerId::new(3);
            let forms = [
                (
                    r#"{"kind":"browse","viewer":3,"step":"next"}"#,
                    ViewerRequest::Browse { viewer, step: BrowseStep::Next },
                ),
                (
                    r#"{"kind":"browse","viewer":3,"step":"previous"}"#,
                    ViewerRequest::Browse { viewer, step: BrowseStep::Previous },
                ),
                (r#"{"kind":"mark","viewer":3}"#, ViewerRequest::Mark { viewer }),
            ];
            for (json, request) in forms {
                assert_eq!(serde_json::from_str::<ViewerRequest>(json).unwrap(), request);
            }
        }

        #[test]
        fn show_reads_its_wire_form() {
            let viewer = ViewerId::new(3);
            let places = [
                (r#"{"kind":"start"}"#, ViewerPlace::Start),
                (r#"{"kind":"end"}"#, ViewerPlace::End),
                (r#"{"kind":"offset","offset":5000000000}"#, ViewerPlace::Offset { offset: 5_000_000_000 }),
                (r#"{"kind":"line","line":5000000000}"#, ViewerPlace::Line { line: 5_000_000_000 }),
                (r#"{"kind":"fraction","of":10000}"#, ViewerPlace::Fraction { of: 10_000 }),
                (r#"{"kind":"row","row":4000000000}"#, ViewerPlace::Row { row: 4_000_000_000 }),
            ];
            for (json, at) in places {
                let json =
                    format!(r#"{{"kind":"show","viewer":3,"at":{json},"before":96,"fills":true,"asked":4000000000}}"#);
                let request = ViewerRequest::Show { viewer, at, before: 96, fills: true, asked: 4_000_000_000 };
                assert_eq!(serde_json::from_str::<ViewerRequest>(&json).unwrap(), request);
            }
        }

        #[test]
        fn set_encoding_reads_its_wire_form() {
            let viewer = ViewerId::new(3);
            for (json, encoding) in [(r#""KOI8-U""#, Some("KOI8-U".to_owned())), ("null", None)] {
                let json = format!(r#"{{"kind":"set-encoding","viewer":3,"encoding":{json}}}"#);
                let request = ViewerRequest::SetEncoding { viewer, encoding };
                assert_eq!(serde_json::from_str::<ViewerRequest>(&json).unwrap(), request);
            }
        }

        #[test]
        fn set_mode_and_reload_read_their_wire_form() {
            let viewer = ViewerId::new(3);
            let forms = [
                (
                    r#"{"kind":"set-mode","viewer":3,"mode":"hex"}"#,
                    ViewerRequest::SetMode { viewer, mode: ViewerMode::Hex },
                ),
                (r#"{"kind":"reload","viewer":3}"#, ViewerRequest::Reload { viewer }),
            ];
            for (json, request) in forms {
                assert_eq!(serde_json::from_str::<ViewerRequest>(json).unwrap(), request);
            }
        }
    }
}
