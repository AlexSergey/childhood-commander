//! The viewer of a file: what is asked of it and what it shows.

mod document;
mod place;
mod request;
mod view;

pub use document::{Align, Block, Document, DocumentItem, Inline, InlineStyle, OutlineItem};
pub use place::read_place;
pub use request::{BrowseStep, CopyWhat, FindHow, FindQuery, TextPoint, ViewerMode, ViewerPlace, ViewerRequest};
pub use view::{
    BrowseView, FactView, FindState, FindView, HexBody, HexRow, LineEndings, TableBody, TableColumn, TableRow,
    TableSort, TextBody, TextRow, TreeBody, TreeKind, TreeRow, VIEWER_ROWS, ViewerBody, ViewerView, WHOLE_TEXT,
    WINDOW_BYTES,
};
