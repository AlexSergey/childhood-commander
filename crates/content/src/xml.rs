//! The reader of XML, by the events of `quick-xml`: a loop, never a recursion. The document type is one event that is
//! skipped, so no entity of a document is expanded and nothing outside of it is opened.

use commander_core::{CancelToken, TreeKind};
use quick_xml::events::attributes::AttrError;
use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;

use crate::tree::{Growing, NoTree, Span, fault};

#[cfg(test)]
mod tests;

/// What a section of text that is taken as it stands begins and ends with.
const SECTION: (&str, &str) = ("<![CDATA[", "]]>");

/// The nodes of `text`. Within one event, of a tag or a comment of any length, the token is not looked at.
pub(crate) fn read(text: &str, cancel: &CancelToken) -> Result<Growing, NoTree> {
    // The reader takes a mark at the start off and counts its places without it.
    let unmarked = text.trim_start_matches('\u{feff}');
    let marks = text.len() - unmarked.len();
    let mut events = Reader::from_str(unmarked);
    let mut document = Document { text, cancel, nodes: Growing::default(), run: None, has_root: false };
    loop {
        document.look()?;
        let from = marks + place(events.buffer_position());
        let Ok(event) = events.read_event() else {
            return Err(document.fault(marks + place(events.error_position())));
        };
        let to = marks + place(events.buffer_position());
        match event {
            Event::Start(tag) => document.begin(&tag, from)?,
            Event::Empty(tag) => {
                document.begin(&tag, from)?;
                document.nodes.end(to);
            }
            Event::End(_) => {
                document.end_run()?;
                document.nodes.end(to);
            }
            Event::Text(words) => document.join(from, to, !words.bytes().all(is_space)),
            Event::CData(section) => document.join(from, to, !section.is_empty()),
            Event::GeneralRef(_) => document.join(from, to, true),
            Event::Comment(_) => {
                document.end_run()?;
                document.nodes.leaf(TreeKind::Comment, None, Span::new(from, to))?;
            }
            Event::Decl(_) | Event::PI(_) | Event::DocType(_) => document.end_run()?,
            Event::Eof => return document.finish(),
        }
    }
}

struct Document<'a> {
    text: &'a str,
    cancel: &'a CancelToken,
    nodes: Growing,
    /// The text, the sections and the references next to each other that are read by now.
    run: Option<Run>,
    has_root: bool,
}

#[derive(Clone, Copy)]
struct Run {
    from: usize,
    to: usize,
    /// Whether it is more than white space.
    is_node: bool,
}

impl Document<'_> {
    fn look(&self) -> Result<(), NoTree> {
        if self.cancel.is_cancelled() { Err(NoTree::Cancelled) } else { Ok(()) }
    }

    fn fault(&self, at: usize) -> NoTree {
        fault(self.text, at, self.cancel)
    }

    fn join(&mut self, from: usize, to: usize, is_node: bool) {
        let run = self.run.get_or_insert(Run { from, to, is_node: false });
        run.to = to;
        run.is_node |= is_node;
    }

    /// Makes the node of the text under way, which only an element may hold.
    fn end_run(&mut self) -> Result<(), NoTree> {
        let Some(Run { from, to, is_node: true }) = self.run.take() else { return Ok(()) };
        if self.nodes.within().is_none() {
            let written = self.text.get(from..to).unwrap_or_default();
            return Err(self.fault(to - written.trim_ascii_start().len()));
        }
        self.nodes.leaf(TreeKind::Text, None, Span::new(from, to))
    }

    /// The element whose tag starts at `from`, and its attributes.
    fn begin(&mut self, tag: &BytesStart<'_>, from: usize) -> Result<(), NoTree> {
        self.end_run()?;
        if self.nodes.within().is_none() && std::mem::replace(&mut self.has_root, true) {
            return Err(self.fault(from));
        }
        let name = tag.name().0;
        if name.is_empty() {
            return Err(self.fault(from));
        }
        // After the `<`; the places of an attribute and of an error in one are counted from here.
        let inside = from + 1;
        let within_tag = |part: &str| inside + (part.as_ptr().addr() - name.as_ptr().addr());
        self.nodes.begin(TreeKind::Element, Some(Span::new(inside, inside + name.len())), from)?;
        for attribute in tag.attributes() {
            self.look()?;
            let attribute = attribute.map_err(|error| self.fault(inside + place_in_tag(&error)))?;
            let (key, value) = (attribute.key.0, &*attribute.value);
            let key_from = within_tag(key);
            let name = Span::new(key_from, key_from + key.len());
            // With the quote that ends it.
            let source = Span::new(key_from, within_tag(value) + value.len() + 1);
            self.nodes.leaf(TreeKind::Attribute, Some(name), source)?;
        }
        Ok(())
    }

    fn finish(mut self) -> Result<Growing, NoTree> {
        self.end_run()?;
        match self.nodes.open_from() {
            Some(from) => Err(self.fault(from)),
            None if !self.has_root => Err(self.fault(self.text.len())),
            None => Ok(self.nodes),
        }
    }
}

/// A place in a text that is in memory.
fn place(at: u64) -> usize {
    usize::try_from(at).unwrap_or(usize::MAX)
}

fn place_in_tag(error: &AttrError) -> usize {
    match *error {
        AttrError::ExpectedEq(at)
        | AttrError::ExpectedValue(at)
        | AttrError::UnquotedValue(at)
        | AttrError::ExpectedQuote(at, _)
        | AttrError::Duplicated(at, _) => at,
    }
}

/// White space as XML has it.
pub(crate) fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n')
}

/// What is between the quotes of an attribute, `source`, whose name is `name` bytes long.
pub(crate) fn quoted(source: &str, name: usize) -> &str {
    let after = source.get(name..).unwrap_or_default();
    let value = after.find(['"', '\'']).and_then(|quote| after.get(quote + 1..after.len() - 1));
    value.unwrap_or_default()
}

/// What is inside of a comment, `source`.
pub(crate) fn commented(source: &str) -> &str {
    let inside = source.strip_prefix("<!--").and_then(|source| source.strip_suffix("-->"));
    inside.unwrap_or(source)
}

/// Whether `written` is its own value: it holds no reference and no section.
pub(crate) fn is_plain(written: &str, has_sections: bool) -> bool {
    next_mark(written.as_bytes(), has_sections).is_none()
}

/// The value of the text of an element, or with no sections that of an attribute, in parts: the character that a
/// reference stands for, then the text to be taken as it stands. The five references of the standard and those of a
/// number are read; any other stays as it is written.
pub(crate) fn parts(written: &str, has_sections: bool) -> impl Iterator<Item = (Option<char>, &str)> {
    let mut left = written;
    std::iter::from_fn(move || {
        if left.is_empty() {
            return None;
        }
        if has_sections && let Some(section) = left.strip_prefix(SECTION.0) {
            let (inside, after) = section.split_once(SECTION.1).unwrap_or((section, ""));
            left = after;
            return Some((None, inside));
        }
        let mut read = None;
        if let Some(reference) = left.strip_prefix('&')
            && let Some(end) = reference_end(reference)
            && reference.as_bytes().get(end) == Some(&b';')
            && let Some(character) = reference.get(..end).and_then(stands_for)
        {
            read = Some(character);
            left = reference.get(end + 1..).unwrap_or_default();
        }
        // Up to the next one, past the first byte: a `&` that is no reference is a part of the text.
        let from = usize::from(read.is_none());
        let end = left.as_bytes().get(from..).and_then(|after| next_mark(after, has_sections));
        let end = if left.is_empty() { 0 } else { end.map_or(left.len(), |end| from + end) };
        let (text, after) = left.split_at_checked(end).unwrap_or((left, ""));
        left = after;
        Some((read, text))
    })
}

/// Where the name of the reference that `after` may begin with stops: at the next `&` or `<` too, so that many `&` with
/// no `;` are looked through once.
fn reference_end(after: &str) -> Option<usize> {
    after.bytes().position(|byte| matches!(byte, b';' | b'&' | b'<'))
}

/// Where a reference, or with `has_sections` a section, may begin.
fn next_mark(bytes: &[u8], has_sections: bool) -> Option<usize> {
    if has_sections { memchr::memchr2(b'&', b'<', bytes) } else { memchr::memchr(b'&', bytes) }
}

/// The character that the reference `&name;` stands for, of those that need no entity of the document.
fn stands_for(name: &str) -> Option<char> {
    let number = |digits: &str, radix: u32| {
        let are_digits = digits.chars().all(|digit| digit.is_digit(radix));
        let code = u32::from_str_radix(digits, radix).ok().filter(|code| are_digits && *code != 0)?;
        char::from_u32(code)
    };
    match name {
        "lt" => Some('<'),
        "gt" => Some('>'),
        "amp" => Some('&'),
        "apos" => Some('\''),
        "quot" => Some('"'),
        _ => {
            let coded = name.strip_prefix('#')?;
            coded.strip_prefix('x').map_or_else(|| number(coded, 10), |digits| number(digits, 16))
        }
    }
}
