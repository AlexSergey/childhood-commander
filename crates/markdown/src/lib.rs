//! A Markdown text read into the core's typed [`Document`].
//!
//! The crate is pure and does no IO. A file is untrusted input: no HTML of it comes through as markup, no text makes it
//! panic, and everything it gives is bounded. A call of the parser cannot be stopped, so what would make it slow is
//! looked for before it runs.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod anchors;
mod builder;
mod front_matter;
mod html;
mod limits;

use std::borrow::Cow;
use std::fmt;

use commander_core::Document;
use front_matter::FrontMatter;

pub use limits::{MARKDOWN_BLOCKS, MARKDOWN_DEPTH, MARKDOWN_INLINES, MARKDOWN_LIMIT, MARKDOWN_NESTING};

/// A document and the addresses in it, which stay as they are written, by their number; the engine reads them with
/// `read_address`.
#[derive(PartialEq, Eq)]
pub struct Read {
    /// The document. `Inline::Image::address` holds the number of the image as text, `Inline::Link::here` is `None`.
    pub document: Document,
    /// The address of each link, by `Inline::Link::link`.
    pub links: Vec<String>,
    /// The address of each image.
    pub images: Vec<String>,
}

/// Prints how large it is, never an address or a word.
impl fmt::Debug for Read {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Read")
            .field("document", &self.document)
            .field("links", &self.links.len())
            .field("images", &self.images.len())
            .finish()
    }
}

/// The document of `text`, at most `MARKDOWN_LIMIT` bytes of it: the caller looks at that.
#[must_use]
pub fn read_markdown(text: &str) -> Read {
    let text = with_plain_line_ends(text);
    let FrontMatter { pairs, is_cut: is_front_cut, body } = front_matter::split(&text);
    let (body, is_cut) = limits::readable(body);
    let mut read = builder::build(body);
    read.document.front_matter = pairs;
    read.document.cut |= is_cut || is_front_cut;
    read
}

/// `text` with every line ended by `\n`. To the parser a lone `\r` ends a line too, but it looks for the end of the next
/// one from there up to a `\n`: 8 MiB of such lines took it 25 s.
fn with_plain_line_ends(text: &str) -> Cow<'_, str> {
    if text.contains('\r') { text.replace("\r\n", "\n").replace('\r', "\n").into() } else { text.into() }
}

#[cfg(test)]
mod tests;
