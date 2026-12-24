//! Markers in markers: they are drawn as often as `use` elements copy, without any of them. A file in which one may
//! have another is refused.

use std::borrow::Cow;
use std::collections::HashSet;

use quick_xml::events::BytesStart;

use super::{NotDrawn, Seen, attributes, id_of, is_over, local, read, value_of};
use crate::copies::plain;
use crate::css::{classes_with_a_marker, is_a_marker};
use crate::tree::{long, short};

/// What the first look at a file finds of its markers, before every class and every name is known.
#[derive(Default)]
pub(super) struct Markers {
    pub(super) count: usize,
    /// Whether something else than an attribute or a class of a tag may set one.
    pub(super) is_unsure: bool,
    /// Whether an element may have another class than its tag says.
    pub(super) has_unsure_classes: bool,
    /// The classes that the style sheets give one to.
    classes: HashSet<String>,
    /// Whether a `use` is in one, with an address or without.
    pub(super) has_uses: bool,
    /// The names of what the `use` elements in markers copy.
    pub(super) copied: HashSet<Vec<u8>>,
}

/// An element that is copied into a marker, the file itself being the first.
#[derive(Clone, Copy, Default)]
struct Part {
    /// The part around it.
    around: u32,
    /// Whether it, or what is in it, sets a marker or copies something.
    is_refused: bool,
}

/// What is said of an element for those in it, beside the number of its part.
const IN_A_MARKER: u32 = 1;
const HAS_A_MARKER: u32 = 2;
const BITS: u32 = 2;

impl Markers {
    pub(super) fn add_sheet(&mut self, sheet: &str) {
        match classes_with_a_marker(sheet) {
            Some(classes) => self.classes.extend(classes.into_iter().map(str::to_owned)),
            None => self.is_unsure = true,
        }
    }

    /// Refuses `text` when a marker may have a marker in it. `is_sure`: whether every name in it is as it is written.
    pub(super) fn check(&self, text: &str, is_sure: bool) -> Result<(), NotDrawn> {
        // One alone that names itself is cut by a browser.
        if self.count < 2 {
            return Ok(());
        }
        let is_unsure = self.is_unsure || (self.has_unsure_classes && !self.classes.is_empty());
        if is_unsure || (!is_sure && self.has_uses) {
            return Err(NotDrawn::TooMuch);
        }
        let mut parts = vec![Part::default()];
        read(text, |around, seen| {
            let Seen::Tag(tag) = seen else { return Ok(around) };
            let mut inside = around;
            if !self.copied.is_empty()
                && let Some(id) = id_of(tag)?
                && self.copied.contains(&plain(&id))
            {
                parts.push(Part { around: around >> BITS, is_refused: false });
                if is_over(parts.len()) {
                    return Err(NotDrawn::TooMuch);
                }
                inside = short(parts.len() - 1) << BITS | (around & (IN_A_MARKER | HAS_A_MARKER));
            }
            let name = tag.name();
            let has_one = self.has_a_marker(tag)?;
            if local(name.0) == "marker" {
                inside |= IN_A_MARKER;
                // It would have the marker of what is around it.
                if around & HAS_A_MARKER != 0 {
                    return Err(NotDrawn::TooMuch);
                }
            }
            if has_one {
                inside |= HAS_A_MARKER;
                if inside & IN_A_MARKER != 0 {
                    return Err(NotDrawn::TooMuch);
                }
            }
            if has_one || local(name.0) == "use" {
                refuse(&mut parts, inside >> BITS);
            }
            Ok(inside)
        })?;
        // The file itself is no element that is copied.
        if parts.iter().skip(1).any(|part| part.is_refused) { Err(NotDrawn::TooMuch) } else { Ok(()) }
    }

    /// Whether `tag` sets a marker, itself or by a class.
    fn has_a_marker(&self, tag: &BytesStart<'_>) -> Result<bool, NotDrawn> {
        for attribute in attributes(tag) {
            let attribute = attribute?;
            let name = attribute.key.0;
            // An entity may be any marker; a class with one was found unsure.
            let value = value_of(&attribute).unwrap_or(Cow::Borrowed("&"));
            let has_one = match name {
                "class" => value.split_ascii_whitespace().any(|class| self.classes.contains(class)),
                _ => is_a_marker(name, &value),
            };
            if has_one {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// Refuses `part` and those around it, up to one that is refused already.
fn refuse(parts: &mut [Part], part: u32) {
    let mut next = part;
    while let Some(part) = parts.get_mut(long(next)).filter(|part| !part.is_refused) {
        part.is_refused = true;
        next = part.around;
    }
}
