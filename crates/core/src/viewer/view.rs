//! What the viewer shows.

use std::fmt;
use std::sync::Arc;

use serde::{Serialize, Serializer};
use ts_rs::TS;

use super::document::Document;
use super::request::{FindQuery, TextPoint, ViewerMode};
use crate::ids::{PanelId, ViewerId};
use crate::text::Text;

/// The most rows a window of a text, of bytes, of a table or of a tree has.
pub const VIEWER_ROWS: u32 = 256;

/// The most text a window has, in bytes of UTF-8 once decoded.
pub const WINDOW_BYTES: usize = 1024 * 1024;

/// The largest file, in bytes, whose text is kept whole for the colours of its language.
pub const WHOLE_TEXT: u64 = 2_000_000;

/// The open viewer as the UI draws it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ViewerView {
    /// The file shown: another number for each.
    pub viewer: ViewerId,
    /// The panel whose entry it is.
    pub panel: PanelId,
    /// The entry's name.
    pub name: String,
    /// The modes the file has, in the order of the enum.
    pub modes: Vec<ViewerMode>,
    /// The mode shown.
    pub mode: ViewerMode,
    /// The info; it fills in as it is known.
    pub facts: Vec<FactView>,
    /// What the mode shows.
    pub body: ViewerBody,
    /// What the user must know of the file.
    pub notes: Vec<Text>,
    /// Its place among the pictures of the panel; `None` for what is no picture, and once the panel left the folder.
    pub browse: Option<BrowseView>,
    /// The search in its text; `None` while there is none.
    pub find: Option<FindView>,
    /// What came of the last act, until the next request of this viewer: what was copied is never in it.
    pub said: Option<Text>,
    /// Whether a link led here: `ViewerRequest::Back` shows the file it is in.
    pub can_go_back: bool,
    /// The number the file had when it was first shown on this way: after `Back` it is that of before, so that what the
    /// window keeps of the place in it is found again.
    pub origin: ViewerId,
}

/// A search and how far it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FindView {
    /// What is searched for.
    pub query: FindQuery,
    /// What came of it.
    pub state: FindState,
}

/// What came of a search.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum FindState {
    /// It goes on.
    Searching {
        /// The part of the file that was looked through, of 10 000.
        done: u16,
    },
    /// It is at the place found.
    Found {
        /// The offset of its row; in the hex mode that of its first byte, and in a table or a tree the place of its row
        /// in the order shown: there `column` is 0. In a tree it follows the row when branches are folded; for one that
        /// is folded away it is the place of the branch.
        #[ts(type = "number")]
        offset: u64,
        /// The UTF-16 units before it in its row.
        column: u32,
        /// Where it ends: in its row, or in the next one when it goes over a cut.
        to: TextPoint,
    },
    /// The file has none.
    NotFound,
    /// Nothing can be searched for by the query.
    Invalid {
        /// Why.
        reason: Text,
    },
}

/// The place of the picture shown among those of its folder, as its panel lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BrowseView {
    /// The place, from 1.
    pub at: u32,
    /// How many there are, the one shown counted also when the panel does not list it any more.
    pub of: u32,
    /// Whether it is selected in the panel.
    pub marked: bool,
}

/// One line of the info.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FactView {
    /// What it says.
    pub label: Text,
    /// Its value.
    pub value: Text,
}

/// What the mode shows.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum ViewerBody {
    /// Nothing is read yet.
    Opening,
    /// It cannot be shown.
    Failed {
        /// Why.
        reason: Text,
    },
    /// The facts, with what the system draws of the file.
    Info {
        /// The address of the system's picture of the file.
        preview: Option<String>,
        /// Whether Quick Look can show it.
        quick_look: bool,
    },
    /// A picture the window draws.
    Image {
        /// The address of the file on the view channel.
        address: String,
        /// The width of the picture as it is seen; `None` for an SVG.
        width: Option<u32>,
        /// The height of the picture as it is seen; `None` for an SVG.
        height: Option<u32>,
        /// The address of the next picture, to be loaded ahead; `None` when there is none, or when the window does not
        /// draw it as it is.
        next: Option<String>,
    },
    /// The rows of a text about a place.
    Text(TextBody),
    /// The rows of the bytes about a place.
    Hex(HexBody),
    /// The rows of a table about a place.
    Table(TableBody),
    /// The rows of a tree about a place.
    Tree(TreeBody),
    /// A Markdown file as a finished document, whole.
    Markdown {
        /// The document. Shared: each view that is told is a copy of the one kept.
        #[serde(serialize_with = "whole")]
        document: Arc<Document>,
        /// As `TextBody::read`; also another one once it is read in another encoding.
        read: u32,
    },
    /// An HTML file as its page, made safe.
    Html {
        /// The address of the page on the view channel; another one each time the file is read.
        address: String,
    },
}

fn whole<S: Serializer>(document: &Arc<Document>, serializer: S) -> Result<S::Ok, S::Error> {
    document.serialize(serializer)
}

/// A window of the rows of a text: at most `VIEWER_ROWS` and `WINDOW_BYTES` of it.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TextBody {
    /// The rows in the file's order, each from where the one before ends; none for an empty file.
    pub rows: Vec<TextRow>,
    /// The size of the file in bytes.
    #[ts(type = "number")]
    pub size: u64,
    /// The offset of the row that was asked for.
    #[ts(type = "number")]
    pub anchor: u64,
    /// The encoding it is read in.
    pub encoding: String,
    /// Whether nothing proves that encoding.
    pub guessed: bool,
    /// How its lines end, as far as they are counted.
    pub endings: LineEndings,
    /// The encodings it may be read in.
    pub encodings: Vec<String>,
    /// The number of the last request that they answer, 0 for none: no `Show` up to it is waited for any more. It is
    /// told also when the rows are those told before, or when a newer request took its place.
    pub answers: u32,
    /// The number of the last request that moved the text and was shown, 0 for none: a `GoTo`, whose row is at
    /// `anchor`, or a `Find`, whose place `ViewerView::find` says. Another number is another move, to a row held before
    /// or not.
    pub gone: u32,
    /// How many times the file was read anew: another number is another text, also one as long as the text before.
    pub read: u32,
    /// The language it is written in, by a name of `commander-content`'s list; `None` for plain text and a log.
    pub language: Option<String>,
    /// Whether the text is kept and may be asked whole: told only once it is. Only a text of a language and of at most
    /// `WHOLE_TEXT` bytes is.
    pub whole: bool,
}

/// A line of a text, or a part of a long one.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TextRow {
    /// Its first byte in the file.
    #[ts(type = "number")]
    pub offset: u64,
    /// Where it ends, its line end included.
    #[ts(type = "number")]
    pub end: u64,
    /// Its text without its line end.
    pub text: String,
    /// The number of its line, from 1; `None` until the lines are counted up to it, and on a row that goes on.
    #[ts(type = "number | null")]
    pub line: Option<u64>,
    /// What the search finds in it, from and to in UTF-16 units; none overlaps another.
    pub marks: Vec<[u32; 2]>,
    /// The UTF-16 units before the row in the whole text; `None` unless it is `whole`.
    pub start: Option<u32>,
}

/// Prints the number of the rows, never their text.
impl fmt::Debug for TextBody {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextBody")
            .field("rows", &self.rows.len())
            .field("size", &self.size)
            .field("anchor", &self.anchor)
            .field("encoding", &self.encoding)
            .field("guessed", &self.guessed)
            .field("endings", &self.endings)
            .field("language", &self.language)
            .field("whole", &self.whole)
            .finish_non_exhaustive()
    }
}

/// Prints the length of the text, never the text.
impl fmt::Debug for TextRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextRow")
            .field("offset", &self.offset)
            .field("end", &self.end)
            .field("text", &self.text.len())
            .field("line", &self.line)
            .field("marks", &self.marks.len())
            .field("start", &self.start)
            .finish()
    }
}

/// A window of the bytes of a file: at most `VIEWER_ROWS`.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HexBody {
    /// The rows in the file's order, each from where the one before ends; none for an empty file.
    pub rows: Vec<HexRow>,
    /// The size of the file in bytes.
    #[ts(type = "number")]
    pub size: u64,
    /// The offset of the row that was asked for.
    #[ts(type = "number")]
    pub anchor: u64,
    /// As `TextBody::answers`.
    pub answers: u32,
    /// As `TextBody::gone`.
    pub gone: u32,
    /// As `TextBody::read`.
    pub read: u32,
}

/// Sixteen bytes of a file; fewer at its end.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HexRow {
    /// Its first byte in the file, a multiple of 16.
    #[ts(type = "number")]
    pub offset: u64,
    /// The bytes.
    pub bytes: Vec<u8>,
    /// One character a byte: the ASCII one, or a dot.
    pub text: String,
    /// What the search finds in it, from and to in bytes of the row; none overlaps another.
    pub marks: Vec<[u8; 2]>,
}

/// Prints the number of the rows, never a byte.
impl fmt::Debug for HexBody {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HexBody")
            .field("rows", &self.rows.len())
            .field("size", &self.size)
            .field("anchor", &self.anchor)
            .finish_non_exhaustive()
    }
}

/// Prints the number of the bytes, never one of them.
impl fmt::Debug for HexRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HexRow")
            .field("offset", &self.offset)
            .field("bytes", &self.bytes.len())
            .field("marks", &self.marks.len())
            .finish_non_exhaustive()
    }
}

/// A window of the rows of a table: at most `VIEWER_ROWS`, and at most `WINDOW_BYTES` of it, though one row at least.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TableBody {
    /// The columns, in the order of the file.
    pub columns: Vec<TableColumn>,
    /// The place of the first of `rows` in the order shown, from 0.
    pub first: u32,
    /// The rows in the order shown.
    pub rows: Vec<TableRow>,
    /// How many rows the table has.
    pub total: u32,
    /// The column they are sorted by; `None` for the order of the file.
    pub sort: Option<TableSort>,
    /// As `TextBody::answers`.
    pub answers: u32,
    /// The number of the last request that moved the table and was shown, 0 for none: a `SortTable`, which goes to the
    /// first row, or a `Find`, whose row `ViewerView::find` says.
    pub gone: u32,
    /// As `TextBody::read`.
    pub read: u32,
}

/// A column of a table.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TableColumn {
    /// Its name in the header; its number, from 1, when it has none.
    pub name: String,
    /// How wide it is wished, in characters.
    pub width: u16,
    /// Whether it holds numbers alone.
    pub numeric: bool,
}

/// A row of a table.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TableRow {
    /// Its number in the file, from 0, whatever the sort.
    pub row: u32,
    /// Its cells, as many as there are columns; a long one is cut and ends with `…`.
    pub cells: Vec<String>,
    /// Whether a cell of it matches the search.
    pub marked: bool,
}

/// What a table is sorted by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TableSort {
    /// The column, from 0.
    pub column: u32,
    /// Whether the highest is first.
    pub descending: bool,
}

/// Prints how large it is, never a name or a cell.
impl fmt::Debug for TableBody {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TableBody")
            .field("columns", &self.columns.len())
            .field("first", &self.first)
            .field("rows", &self.rows.len())
            .field("total", &self.total)
            .field("sort", &self.sort)
            .finish_non_exhaustive()
    }
}

/// Prints the length of the name, never the name.
impl fmt::Debug for TableColumn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TableColumn")
            .field("name", &self.name.len())
            .field("width", &self.width)
            .field("numeric", &self.numeric)
            .finish()
    }
}

/// Prints the number of the cells, never one of them.
impl fmt::Debug for TableRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TableRow")
            .field("row", &self.row)
            .field("cells", &self.cells.len())
            .field("marked", &self.marked)
            .finish()
    }
}

/// A window of the rows of a tree, the nodes that are not folded away: at most `VIEWER_ROWS`, and at most
/// `WINDOW_BYTES` of it, though one row at least.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TreeBody {
    /// The place of the first of `rows` among the nodes shown, from 0.
    pub first: u32,
    /// The rows in the order of the file.
    pub rows: Vec<TreeRow>,
    /// How many nodes are shown.
    pub total: u32,
    /// Another number once branches were folded or opened: each row may be at another place since.
    pub folds: u32,
    /// As `TextBody::answers`; a `Fold` is answered once the rows show it.
    pub answers: u32,
    /// The number of the last request that moved the tree and was shown, 0 for none: a `Find`, whose row
    /// `ViewerView::find` says. A `Fold` moves nothing.
    pub gone: u32,
    /// As `TextBody::read`.
    pub read: u32,
}

/// A node of a tree.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TreeRow {
    /// Its number, by its place in the file, from 0, whatever is folded.
    pub node: u32,
    /// How many nodes it is inside of.
    pub depth: u16,
    /// The place among the nodes shown of the one it is in; `None` for the root.
    pub parent: Option<u32>,
    /// Its place among the children of that one, from 1.
    pub at: u32,
    /// How many children that one has.
    pub of: u32,
    /// The name of a member, of an element or of an attribute, the place of an item; `None` for the root of JSON and
    /// for a text and a comment of XML. A long one is cut and ends with `…`.
    pub name: Option<String>,
    /// A text without its quotes, its escapes or references read, a comment without its marks, anything else as it is
    /// written; empty for an object, an array and an element. A text and a comment of XML are without the white space
    /// at their ends. Cut as `name`.
    pub value: String,
    /// What it is.
    pub kind: TreeKind,
    /// How many children it has.
    pub children: u32,
    /// Whether they are shown.
    pub open: bool,
    /// Whether its name or its value matches the search.
    pub marked: bool,
}

/// What a node of a tree is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum TreeKind {
    /// Members with names.
    Object,
    /// Items in a row.
    Array,
    /// A text.
    Text,
    /// A number.
    Number,
    /// True or false.
    Flag,
    /// Nothing.
    Null,
    /// An element of XML.
    Element,
    /// An attribute of an element.
    Attribute,
    /// A comment of XML.
    Comment,
}

/// Prints how large it is, never a name or a value.
impl fmt::Debug for TreeBody {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TreeBody")
            .field("first", &self.first)
            .field("rows", &self.rows.len())
            .field("total", &self.total)
            .field("folds", &self.folds)
            .finish_non_exhaustive()
    }
}

/// Prints the lengths of the name and the value, never one of them.
impl fmt::Debug for TreeRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TreeRow")
            .field("node", &self.node)
            .field("depth", &self.depth)
            .field("name", &self.name.as_ref().map(String::len))
            .field("value", &self.value.len())
            .field("kind", &self.kind)
            .field("children", &self.children)
            .field("open", &self.open)
            .field("marked", &self.marked)
            .finish_non_exhaustive()
    }
}

/// How the lines of a text end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum LineEndings {
    /// By `\n`.
    Lf,
    /// By `\r\n`.
    Crlf,
    /// By a lone `\r`.
    Cr,
    /// By more than one of them.
    Mixed,
    /// No line ends.
    None,
}

/// Prints the kind and sizes: never an address, which holds its session's token, nor anything of the file.
impl fmt::Debug for ViewerBody {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Opening => f.write_str("Opening"),
            Self::Failed { reason } => f.debug_struct("Failed").field("reason", reason).finish(),
            Self::Info { preview, quick_look } => {
                f.debug_struct("Info").field("preview", &preview.is_some()).field("quick_look", quick_look).finish()
            }
            Self::Image { address: _, width, height, next } => f
                .debug_struct("Image")
                .field("width", width)
                .field("height", height)
                .field("next", &next.is_some())
                .finish_non_exhaustive(),
            Self::Text(body) => f.debug_tuple("Text").field(body).finish(),
            Self::Hex(body) => f.debug_tuple("Hex").field(body).finish(),
            Self::Table(body) => f.debug_tuple("Table").field(body).finish(),
            Self::Tree(body) => f.debug_tuple("Tree").field(body).finish(),
            Self::Markdown { document, read } => {
                f.debug_struct("Markdown").field("document", document).field("read", read).finish()
            }
            Self::Html { address: _ } => f.debug_struct("Html").finish_non_exhaustive(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::document::{Block, Inline};
    use super::*;

    mod negative {
        use super::super::*;
        use super::{markdown, table, tree};

        #[test]
        fn a_tree_never_prints_what_it_holds() {
            let body = tree("secret");

            assert_eq!(
                format!("{:?}", body.rows[0]),
                "TreeRow { node: 9, depth: 2, name: Some(6), value: 6, kind: Text, children: 0, open: false, marked: \
                 true, .. }"
            );
            assert_eq!(
                format!("{:?}", ViewerBody::Tree(body)),
                "Tree(TreeBody { first: 7, rows: 1, total: 12, folds: 4, .. })"
            );
        }

        #[test]
        fn a_document_never_prints_what_it_holds() {
            assert_eq!(
                format!("{:?}", markdown("secret")),
                "Markdown { document: Document { front_matter: 0, blocks: 1, outline: 0, cut: true }, read: 3 }"
            );
        }

        #[test]
        fn a_table_never_prints_what_it_holds() {
            let body = table("secret");

            assert_eq!(format!("{:?}", body.columns[0]), "TableColumn { name: 6, width: 6, numeric: false }");
            assert_eq!(format!("{:?}", body.rows[0]), "TableRow { row: 9, cells: 1, marked: true }");
            assert_eq!(
                format!("{:?}", ViewerBody::Table(body)),
                "Table(TableBody { columns: 1, first: 7, rows: 1, total: 12, sort: Some(TableSort { column: 0, \
                 descending: true }), .. })"
            );
        }

        #[test]
        fn a_body_never_prints_its_address() {
            let address = "view://localhost/0123456789abcdef0123456789abcdef/f/secret.png".to_owned();
            let bodies = [
                (
                    ViewerBody::Image {
                        address: address.clone(),
                        width: Some(3),
                        height: Some(4),
                        next: Some(address.clone()),
                    },
                    "Image",
                ),
                (ViewerBody::Html { address: address.clone() }, "Html"),
                (ViewerBody::Info { preview: Some(address), quick_look: true }, "Info"),
            ];
            for (body, kind) in bodies {
                let printed = format!("{body:?}");

                assert!(printed.starts_with(kind), "{printed}");
                for secret in ["0123456789abcdef", "view://", "secret"] {
                    assert!(!printed.contains(secret), "{printed}");
                }
            }
        }

        #[test]
        fn a_text_never_prints_what_it_holds() {
            let row = TextRow {
                offset: 7,
                end: 14,
                text: "secret".to_owned(),
                line: Some(2),
                marks: vec![[0, 2]],
                start: Some(0),
            };
            let printed_row = format!("{row:?}");
            let body = TextBody {
                rows: vec![row],
                size: 14,
                anchor: 7,
                encoding: "UTF-8".to_owned(),
                guessed: true,
                endings: LineEndings::Lf,
                encodings: vec!["UTF-8".to_owned()],
                answers: 0,
                gone: 0,
                read: 1,
                language: Some("Rust".to_owned()),
                whole: true,
            };

            assert_eq!(printed_row, "TextRow { offset: 7, end: 14, text: 6, line: Some(2), marks: 1, start: Some(0) }");
            assert_eq!(
                format!("{:?}", ViewerBody::Text(body)),
                r#"Text(TextBody { rows: 1, size: 14, anchor: 7, encoding: "UTF-8", guessed: true, endings: Lf, language: Some("Rust"), whole: true, .. })"#
            );
        }

        #[test]
        fn bytes_are_never_printed() {
            let row = HexRow { offset: 16, bytes: vec![83, 101], text: "Se".to_owned(), marks: vec![[0, 1]] };
            let printed_row = format!("{row:?}");
            let body = HexBody { rows: vec![row], size: 18, anchor: 16, answers: 5, gone: 2, read: 1 };

            assert_eq!(printed_row, "HexRow { offset: 16, bytes: 2, marks: 1, .. }");
            assert_eq!(format!("{:?}", ViewerBody::Hex(body)), "Hex(HexBody { rows: 1, size: 18, anchor: 16, .. })");
        }
    }

    fn markdown(text: &str) -> ViewerBody {
        let inlines = vec![Inline::Text { text: text.to_owned() }];
        let document = Document {
            front_matter: Vec::new(),
            blocks: vec![Block::Paragraph { inlines }],
            outline: Vec::new(),
            cut: true,
        };
        ViewerBody::Markdown { document: Arc::new(document), read: 3 }
    }

    fn table(cell: &str) -> TableBody {
        TableBody {
            columns: vec![TableColumn { name: cell.to_owned(), width: 6, numeric: false }],
            first: 7,
            rows: vec![TableRow { row: 9, cells: vec![cell.to_owned()], marked: true }],
            total: 12,
            sort: Some(TableSort { column: 0, descending: true }),
            answers: 5,
            gone: 2,
            read: 3,
        }
    }

    fn tree(value: &str) -> TreeBody {
        TreeBody {
            first: 7,
            rows: vec![TreeRow {
                node: 9,
                depth: 2,
                parent: Some(3),
                at: 1,
                of: 5,
                name: Some(value.to_owned()),
                value: value.to_owned(),
                kind: TreeKind::Text,
                children: 0,
                open: false,
                marked: true,
            }],
            total: 12,
            folds: 4,
            answers: 5,
            gone: 2,
            read: 3,
        }
    }

    mod positive {
        use super::super::*;
        use super::{markdown, table, tree};
        use crate::texts::{
            VIEWER_COPIED, VIEWER_FACT_VALUE, VIEWER_FAILED_GONE, VIEWER_FIND_BAD_PATTERN, VIEWER_KIND_TEXT, core_text,
        };
        use crate::viewer::FindHow;

        #[test]
        fn a_search_has_its_wire_form() {
            let states = [
                (FindState::Searching { done: 1_200 }, serde_json::json!({ "kind": "searching", "done": 1_200 })),
                (
                    FindState::Found {
                        offset: 5_000_000_000,
                        column: 7,
                        to: TextPoint { offset: 5_000_000_009, column: 2 },
                    },
                    serde_json::json!({
                        "kind": "found", "offset": 5_000_000_000_u64, "column": 7,
                        "to": { "offset": 5_000_000_009_u64, "column": 2 },
                    }),
                ),
                (FindState::NotFound, serde_json::json!({ "kind": "not-found" })),
                (
                    FindState::Invalid { reason: core_text(VIEWER_FIND_BAD_PATTERN) },
                    serde_json::json!({
                        "kind": "invalid", "reason": { "key": "core.viewer.find.bad-pattern", "args": {} },
                    }),
                ),
            ];
            for (state, json) in states {
                let query =
                    FindQuery { text: "a(".to_owned(), how: FindHow::Regex, match_case: false, whole_words: true };
                let query_json =
                    serde_json::json!({ "text": "a(", "how": "regex", "matchCase": false, "wholeWords": true });
                assert_eq!(
                    serde_json::to_value(FindView { query, state }).unwrap(),
                    serde_json::json!({ "query": query_json, "state": json })
                );
            }
        }

        #[test]
        fn a_view_has_its_wire_form() {
            let view = ViewerView {
                viewer: ViewerId::new(3),
                panel: PanelId::Left,
                name: "a.txt".to_owned(),
                modes: vec![ViewerMode::Info],
                mode: ViewerMode::Info,
                facts: vec![FactView { label: core_text(VIEWER_FACT_VALUE), value: core_text(VIEWER_KIND_TEXT) }],
                body: ViewerBody::Info { preview: None, quick_look: false },
                notes: Vec::new(),
                browse: Some(BrowseView { at: 2, of: 5, marked: true }),
                find: None,
                said: Some(core_text(VIEWER_COPIED)),
                can_go_back: true,
                origin: ViewerId::new(1),
            };
            let text = |key: &str| serde_json::json!({ "key": key, "args": {} });
            assert_eq!(
                serde_json::to_value(&view).unwrap(),
                serde_json::json!({
                    "viewer": 3,
                    "panel": "left",
                    "name": "a.txt",
                    "modes": ["info"],
                    "mode": "info",
                    "facts": [{ "label": text("core.viewer.fact.value"), "value": text("core.viewer.kind.text") }],
                    "body": { "kind": "info", "preview": null, "quickLook": false },
                    "notes": [],
                    "browse": { "at": 2, "of": 5, "marked": true },
                    "find": null,
                    "said": text("core.viewer.copied"),
                    "canGoBack": true,
                    "origin": 1,
                })
            );
        }

        #[test]
        fn a_markdown_body_is_tagged() {
            assert_eq!(
                serde_json::to_value(markdown("a")).unwrap(),
                serde_json::json!({
                    "kind": "markdown",
                    "document": {
                        "frontMatter": [],
                        "blocks": [{ "kind": "paragraph", "inlines": [{ "kind": "text", "text": "a" }] }],
                        "outline": [],
                        "cut": true,
                    },
                    "read": 3,
                })
            );
        }

        #[test]
        fn an_html_body_is_tagged() {
            let address = "view://localhost/t/f/page.html".to_owned();
            assert_eq!(
                serde_json::to_value(ViewerBody::Html { address: address.clone() }).unwrap(),
                serde_json::json!({ "kind": "html", "address": address })
            );
        }

        #[test]
        fn each_body_has_its_wire_form() {
            let text = |key: &str| serde_json::json!({ "key": key, "args": {} });
            let bodies = [
                (ViewerBody::Opening, serde_json::json!({ "kind": "opening" })),
                (
                    ViewerBody::Failed { reason: core_text(VIEWER_FAILED_GONE) },
                    serde_json::json!({ "kind": "failed", "reason": text("core.viewer.failed.gone") }),
                ),
                (
                    ViewerBody::Image {
                        address: "view://localhost/t/f/a.png".to_owned(),
                        width: Some(3),
                        height: None,
                        next: Some("view://localhost/t/f/b.png".to_owned()),
                    },
                    serde_json::json!({
                        "kind": "image", "address": "view://localhost/t/f/a.png", "width": 3, "height": null,
                        "next": "view://localhost/t/f/b.png",
                    }),
                ),
                (
                    ViewerBody::Text(TextBody {
                        rows: vec![TextRow {
                            offset: 0,
                            end: 2,
                            text: "a".to_owned(),
                            line: Some(1),
                            marks: vec![[0, 1]],
                            start: Some(0),
                        }],
                        size: 2,
                        anchor: 0,
                        encoding: "UTF-8".to_owned(),
                        guessed: false,
                        endings: LineEndings::Crlf,
                        encodings: vec!["UTF-8".to_owned(), "KOI8-U".to_owned()],
                        answers: 5,
                        gone: 2,
                        read: 3,
                        language: Some("Rust".to_owned()),
                        whole: true,
                    }),
                    serde_json::json!({
                        "kind": "text", "rows": [{ "offset": 0, "end": 2, "text": "a", "line": 1, "marks": [[0, 1]], "start": 0 }], "size": 2,
                        "anchor": 0, "encoding": "UTF-8", "guessed": false, "endings": "crlf",
                        "encodings": ["UTF-8", "KOI8-U"],
                        "answers": 5, "gone": 2, "read": 3, "language": "Rust", "whole": true,
                    }),
                ),
                (
                    ViewerBody::Hex(HexBody {
                        rows: vec![HexRow {
                            offset: 5_000_000_000,
                            bytes: vec![77, 0],
                            text: "M.".to_owned(),
                            marks: vec![[1, 2]],
                        }],
                        size: 5_000_000_002,
                        anchor: 5_000_000_000,
                        answers: 5,
                        gone: 2,
                        read: 3,
                    }),
                    serde_json::json!({
                        "kind": "hex",
                        "rows": [{ "offset": 5_000_000_000_u64, "bytes": [77, 0], "text": "M.", "marks": [[1, 2]] }],
                        "size": 5_000_000_002_u64, "anchor": 5_000_000_000_u64, "answers": 5, "gone": 2, "read": 3,
                    }),
                ),
            ];
            for (body, json) in bodies {
                assert_eq!(serde_json::to_value(&body).unwrap(), json);
            }
        }

        #[test]
        fn a_table_is_tagged() {
            assert_eq!(
                serde_json::to_value(ViewerBody::Table(table("a"))).unwrap(),
                serde_json::json!({
                    "kind": "table", "columns": [{ "name": "a", "width": 6, "numeric": false }], "first": 7,
                    "rows": [{ "row": 9, "cells": ["a"], "marked": true }], "total": 12,
                    "sort": { "column": 0, "descending": true }, "answers": 5, "gone": 2, "read": 3,
                })
            );
            let unsorted = ViewerBody::Table(TableBody { sort: None, ..table("a") });
            assert_eq!(serde_json::to_value(unsorted).unwrap()["sort"], serde_json::Value::Null);
        }

        #[test]
        fn a_tree_is_tagged() {
            assert_eq!(
                serde_json::to_value(ViewerBody::Tree(tree("a"))).unwrap(),
                serde_json::json!({
                    "kind": "tree", "first": 7,
                    "rows": [{
                        "node": 9, "depth": 2, "parent": 3, "at": 1, "of": 5, "name": "a", "value": "a",
                        "kind": "text", "children": 0, "open": false, "marked": true,
                    }],
                    "total": 12, "folds": 4, "answers": 5, "gone": 2, "read": 3,
                })
            );
            let kinds = [
                (TreeKind::Object, "object"),
                (TreeKind::Array, "array"),
                (TreeKind::Number, "number"),
                (TreeKind::Flag, "flag"),
                (TreeKind::Null, "null"),
            ];
            for (kind, form) in kinds {
                assert_eq!(serde_json::to_value(kind).unwrap(), serde_json::json!(form));
            }
        }

        #[test]
        fn the_line_endings_have_their_wire_form() {
            let forms = [
                (LineEndings::Lf, "lf"),
                (LineEndings::Crlf, "crlf"),
                (LineEndings::Cr, "cr"),
                (LineEndings::Mixed, "mixed"),
                (LineEndings::None, "none"),
            ];
            for (endings, form) in forms {
                assert_eq!(serde_json::to_value(endings).unwrap(), serde_json::json!(form));
            }
        }
    }
}
