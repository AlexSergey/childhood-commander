//! What a browser makes of an SVG file, counted before one is given it: what its `use` elements copy, by the rules of a
//! page. A file is given as it is, while a page is written anew: so whatever would let a browser make something else
//! than what is counted here is refused.
//!
//! The file is read as XML by its events, in loops alone. No entity is expanded: one that could bring elements along is
//! refused, and any other is only text.

use std::borrow::Cow;
use std::hash::{BuildHasher, RandomState};

use quick_xml::escape::{resolve_predefined_entity, unescape};
use quick_xml::events::attributes::Attribute;
use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;

use crate::copies::{Copies, named, plain};
use crate::measure::{PAGE_COPIES, PAGE_DEPTH};
use crate::tree::short;
use look::{Found, Look};

mod look;
mod markers;
mod subset;

#[cfg(test)]
mod tests;

/// How long an entity is taken to be, whatever it stands for: it may name others, which name others.
const ENTITY: u32 = 1_000_000;

/// Why an SVG is not to be given to a browser.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NotDrawn {
    /// For one of these reasons:
    ///
    /// - its `use` elements copy more than `PAGE_COPIES`, by the count of a page, or each other in a circle;
    /// - more than `PAGE_DEPTH` elements lie in each other;
    /// - an entity may bring elements along;
    /// - it holds anything but a picture or a font in a `data:` address, or an entity may be a part of one;
    /// - markers may lie in markers;
    /// - a `use` is in it, and what it copies may be changed by a default of the document type, an entity or an
    ///   animation.
    #[error("the drawing copies too much, or nobody knows how much")]
    TooMuch,
    /// It is not well-formed: a browser draws nothing of it.
    #[error("the drawing is not valid XML")]
    Invalid {
        /// The line, from 1.
        line: u64,
    },
}

/// What is read of the file, in its order.
enum Seen<'a> {
    /// What stands between `<!DOCTYPE` and its `>`.
    DocType(&'a str),
    /// A tag that begins an element.
    Tag(&'a BytesStart<'a>),
    /// A text, a part of one, or the character of a reference.
    Text(&'a str),
    /// An entity of the document type.
    Entity,
    /// What stands between `<?` and `?>`.
    Instruction(&'a str),
}

/// Whether a browser may be given the SVG file `text`. Pure. It takes as long as `text` is, which the caller limits.
pub fn check_svg(text: &str) -> Result<(), NotDrawn> {
    copied(text).map(|_| ())
}

/// What the `use` elements of the SVG `text` copy, by the count of a page, when a browser may be given it.
pub(crate) fn copied(text: &str) -> Result<u64, NotDrawn> {
    let hasher = RandomState::new();
    let hash_of = |name: Vec<u8>| hasher.hash_one(name);
    let mut uses = Vec::new();
    // With an address or without.
    let mut has_uses = false;
    let mut look = Look::default();
    read(text, |around, seen| {
        let inside = look.see(around, &seen)?;
        if let Seen::Tag(tag) = seen {
            has_uses |= local(tag.name().0) == "use";
            uses.extend(copied_by(tag)?.map(&hash_of));
        }
        if is_over(uses.len()) { Err(NotDrawn::TooMuch) } else { Ok(inside) }
    })?;
    let Found { is_sure, markers } = look.end()?;
    markers.check(text, is_sure)?;
    // Also when no tag says an address: one may come from elsewhere.
    if has_uses && !is_sure {
        return Err(NotDrawn::TooMuch);
    }
    if uses.is_empty() {
        return Ok(0);
    }

    let mut copies = Copies::of(uses.into_iter());
    let mut parts = 0;
    // Copied once every element has its part.
    let mut waiting = Vec::new();
    read(text, |around, seen| {
        match seen {
            Seen::DocType(_) | Seen::Instruction(_) => {}
            Seen::Text(text) => copies.add(around, 0, short(text.len())),
            Seen::Entity => copies.add(around, 0, ENTITY),
            Seen::Tag(tag) => {
                let id = id_of(tag)?.map(|id| hash_of(plain(&id)));
                let part = copies.part(around, id);
                copies.add(part, length_of(tag), 0);
                waiting.extend(copied_by(tag)?.map(|name| (part, hash_of(name))));
                parts += usize::from(part != around);
                return if is_over(parts) { Err(NotDrawn::TooMuch) } else { Ok(part) };
            }
        }
        Ok(around)
    })?;
    for (part, id) in waiting {
        copies.copy(part, id);
    }
    copies.count().filter(|count| *count <= PAGE_COPIES).ok_or(NotDrawn::TooMuch)
}

fn is_over(count: usize) -> bool {
    u64::try_from(count).unwrap_or(u64::MAX) > PAGE_COPIES
}

/// Reads all of `text` by `see`, which is given the part around what it sees and says the part of an element: whatever
/// it likes, 0 being the file itself.
fn read(text: &str, mut see: impl FnMut(u32, Seen<'_>) -> Result<u32, NotDrawn>) -> Result<(), NotDrawn> {
    let mut events = Reader::from_str(text);
    let mut open: Vec<u32> = Vec::new();
    loop {
        let at = events.buffer_position();
        let invalid = |at: u64| {
            let before = text.as_bytes().iter().take(usize::try_from(at).unwrap_or(usize::MAX));
            let lines = before.filter(|byte| **byte == b'\n').count();
            NotDrawn::Invalid { line: u64::try_from(lines).unwrap_or(u64::MAX).saturating_add(1) }
        };
        let Ok(event) = events.read_event() else { return Err(invalid(events.error_position())) };
        let around = open.last().copied().unwrap_or_default();
        let seen = match &event {
            Event::DocType(doctype) => see(around, Seen::DocType(doctype)),
            Event::Start(tag) => see(around, Seen::Tag(tag)).map(|part| open.push(part)).map(|()| 0),
            Event::Empty(tag) => see(around, Seen::Tag(tag)),
            Event::Text(words) => see(around, Seen::Text(words)),
            Event::CData(words) => see(around, Seen::Text(words)),
            Event::GeneralRef(name) => match name.resolve_char_ref() {
                Ok(Some(character)) => see(around, Seen::Text(character.encode_utf8(&mut [0; 4]))),
                Ok(None) => see(around, resolve_predefined_entity(name).map_or(Seen::Entity, Seen::Text)),
                Err(_) => Err(FAULT),
            },
            Event::PI(words) => see(around, Seen::Instruction(words)),
            Event::End(_) => Ok(open.pop().unwrap_or_default()),
            Event::Comment(_) | Event::Decl(_) => Ok(0),
            Event::Eof if open.is_empty() => return Ok(()),
            Event::Eof => return Err(invalid(u64::MAX)),
        };
        if let Err(NotDrawn::Invalid { .. }) = seen {
            return Err(invalid(at));
        }
        seen?;
        if open.len() > PAGE_DEPTH {
            return Err(NotDrawn::TooMuch);
        }
    }
}

/// A fault in what was just read, which `read` knows the place of.
const FAULT: NotDrawn = NotDrawn::Invalid { line: 0 };

fn attributes<'a>(tag: &'a BytesStart<'_>) -> impl Iterator<Item = Result<Attribute<'a>, NotDrawn>> {
    // Two of one name are no XML: a browser draws nothing of it. To look for them here would take long.
    let mut attributes = tag.attributes();
    attributes.with_checks(false);
    attributes.map(|attribute| attribute.map_err(|_| FAULT))
}

/// What stands after the prefix of a name.
fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

/// The value of `attribute` as a browser reads it; `None` for one with an entity of the document type.
fn value_of<'a>(attribute: &'a Attribute<'_>) -> Option<Cow<'a, str>> {
    // White space as it is written is a space, and an escape of it stays.
    let value: &str = &attribute.value;
    if value.contains(['\t', '\n', '\r']) {
        return unescape(&value.replace(['\t', '\n', '\r'], " ")).ok().map(|value| Cow::Owned(value.into_owned()));
    }
    unescape(value).ok()
}

/// The names that `tag`, when it is a `use`, copies the elements of: of its addresses, `href` goes before those with a
/// prefix, as in a browser, which takes one of these alone.
fn copied_by(tag: &BytesStart<'_>) -> Result<impl Iterator<Item = Vec<u8>>, NotDrawn> {
    let mut own = None;
    let mut prefixed = Vec::new();
    if local(tag.name().0) == "use" {
        for attribute in attributes(tag) {
            let attribute = attribute?;
            let name = attribute.key.0;
            if local(name) == "href" {
                let copied = value_of(&attribute).as_deref().and_then(named);
                if name == "href" {
                    own = Some(copied);
                } else {
                    prefixed.push(copied);
                }
                if is_over(prefixed.len()) {
                    return Err(NotDrawn::TooMuch);
                }
            }
        }
    }
    let copied = own.map_or(prefixed, |own| vec![own]);
    Ok(copied.into_iter().flatten())
}

fn id_of(tag: &BytesStart<'_>) -> Result<Option<String>, NotDrawn> {
    for attribute in attributes(tag) {
        let attribute = attribute?;
        if attribute.key.0 == "id" {
            return Ok(value_of(&attribute).map(Cow::into_owned));
        }
    }
    Ok(None)
}

/// How long `tag` is, with what its entities may stand for.
fn length_of(tag: &BytesStart<'_>) -> u32 {
    let entities = tag.attributes_raw().split('&').skip(1).filter(|after| {
        let name = after.split_once(';').map_or(*after, |(name, _)| name);
        !name.starts_with('#') && resolve_predefined_entity(name).is_none()
    });
    short(entities.count()).saturating_mul(ENTITY).saturating_add(short(tag.len()))
}
