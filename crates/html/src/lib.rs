//! An HTML text written again without anything that runs, embeds, sends or loads from the web.
//!
//! The crate is pure and does no IO. A file is untrusted input, and a browser may read a hostile text differently from
//! our tokenizer. So no piece of the text is copied: the page is written anew from its tokens, and what is written has
//! nothing left that can be read in two ways. A tree is built of it to refuse a page of which a browser would make too
//! much, and to know what lies in a marker. What CSS asks for stays, but for an SVG in its own address: the policy the
//! page is served with is the barrier there.
//!
//! An SVG file is given as it is, once `check_svg` counted what it copies, and a style sheet once `check_style` did so
//! with the SVGs in it.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod address;
mod attributes;
mod copies;
mod css;
mod drawings;
mod limits;
mod looks;
mod measure;
mod quirks;
mod sink;
mod style;
mod svg;
mod tree;
mod write;

use std::fmt;
use std::path::Path;

use html5ever::tendril::StrTendril;
use html5ever::tokenizer::{BufferQueue, Tokenizer, TokenizerOpts};
use limits::Attributes;
use measure::Builder;
use sink::Sink;

pub use drawings::check_style;
pub use limits::PAGE_ATTRIBUTES;
pub use measure::{PAGE_COPIES, PAGE_DEPTH};
pub use sink::PAGE_LINKS;
pub use svg::{NotDrawn, check_svg};

/// A page without scripts, and what was left out of it.
#[derive(Clone, PartialEq, Eq)]
pub struct SafePage {
    /// The page, in UTF-8. It is at most six times as long as the text it was made of, its numbered links aside.
    pub html: String,
    /// The addresses of the links that leave the page for the web, each as `read_address` gave it (`Address::Web`), in
    /// the order of the page. The n-th, from 0, is written in `html` as `<links_at><n>`. At most `PAGE_LINKS`, each at
    /// most `ADDRESS_LENGTH` bytes.
    pub links: Vec<String>,
    /// `script` elements, `on…` attributes and addresses that run a script.
    pub scripts: u32,
    /// Tags whose picture is on the web, each once.
    pub remote_images: u32,
    /// Style sheets that are not a file of the page's folder.
    pub remote_styles: u32,
    /// `iframe`, `frame`, `object`, `embed`, `applet`, `portal`, `fencedframe`.
    pub frames: u32,
    /// `video` and `audio` elements with an address of any kind, on the web or not.
    pub media: u32,
}

/// Prints counts and lengths, never an address or a word.
impl fmt::Debug for SafePage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SafePage")
            .field("html", &self.html.len())
            .field("links", &self.links.len())
            .field("scripts", &self.scripts)
            .field("remote_images", &self.remote_images)
            .field("remote_styles", &self.remote_styles)
            .field("frames", &self.frames)
            .field("media", &self.media)
            .finish()
    }
}

/// The page is not to be given to a browser, for one of these reasons:
///
/// - more than `PAGE_DEPTH` elements lie in each other, or a tag has more than `PAGE_ATTRIBUTES` attributes;
/// - a browser would make more than `PAGE_COPIES` elements that nobody wrote, or of what `use` elements copy;
/// - `use` elements copy each other in a circle;
/// - more than 512 `marquee` are in it, closed ones too;
/// - a format is moved below eight blocks and past another format, which the web view does in a way of its own;
/// - so much is open at once, or is looked through for all the tags together, that measuring the page would take long.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the page is nested too deep")]
pub struct TooDeep;

/// The page of `html` that a browser may be given. Pure.
///
/// `page`: the file shown, relative to its root, from which its links are read. `links_at`: what stands before the
/// number of a link, `view://localhost/<token>/l/` in the app; it is ours, never a word of the file. The caller limits
/// the length of `html`: nothing stops the call.
pub fn make_safe(html: &str, page: &Path, links_at: &str) -> Result<SafePage, TooDeep> {
    let (safe, _) = rewrite(html, Sink::new(page, links_at, Builder::new(false)))?;
    // Where no `select` is written, browsers of today and older ones make the same.
    if safe.html.contains("<select") {
        rewrite(html, Sink::new(page, links_at, Builder::new(true)))?;
    }
    Ok(safe)
}

/// The page, and the builder that was given each token of it.
fn rewrite(html: &str, sink: Sink<'_>) -> Result<(SafePage, Builder), TooDeep> {
    let html = html.strip_prefix('\u{feff}').unwrap_or(html);
    // The tokenizer would take the mark away from the start of every piece.
    let options = TokenizerOpts { discard_bom: false, ..TokenizerOpts::default() };
    let tokenizer = Tokenizer::new(sink, options);
    let mut attributes = Attributes::default();
    let input = BufferQueue::default();
    // A tag, a comment and a document type end with a `>`, so what is read, and how, never changes inside a piece.
    for piece in html.split_inclusive('>') {
        attributes.read(piece, &tokenizer.sink.reading())?;
        input.push_back(StrTendril::from_slice(piece));
        // The sink never asks the tokenizer to stop, so it always takes the whole piece.
        let _ = tokenizer.feed(&input);
        if tokenizer.sink.ended_a_token()? {
            attributes.rest();
        }
    }
    tokenizer.end();
    tokenizer.sink.finish()
}

#[cfg(test)]
mod tests;
