//! What a file of Childhood Commander holds, read from its bytes.
//!
//! The crate does no IO: the bytes come through [`Bytes`] or as a slice, so the engine reads a disk through its port and a
//! test reads memory. A file is untrusted input: nothing here may panic on any bytes.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod bytes;
mod detect;
mod encodings;
mod find;
mod hex;
mod index;
mod json;
mod language;
mod line_ends;
mod orientation;
mod picture;
mod rows;
mod table;
mod tree;
mod xml;

pub use bytes::{Blocks, Bytes, READ_BLOCK};
pub use detect::{FileKind, HEAD_BYTES, PictureKind, detect, is_named_as_shown, is_picture_name};
pub use encodings::{ENCODINGS, Guess, TextEncoding, guess_encoding, text_of_xml};
pub use find::{FIND_BLOCK, FindProblem, FindStep, Finder, REGEX_SIZE, WINDOW_MARKS};
pub use hex::{HEX_ROW, hex_rows, hex_text};
pub use index::{INDEX_BLOCK, LineIndex};
pub use language::{LANGUAGES, language_of};
pub use orientation::picture_quarter_turned;
pub use picture::picture_size;
pub use rows::{ROW_BYTES, RawRow, row_start, rows_before, rows_from};
pub use table::{NoTable, TABLE_COLUMNS, TABLE_ROWS, Table};
pub use tree::{NoTree, TREE_DEPTH, TREE_NODES, Tree, TreeNode};
