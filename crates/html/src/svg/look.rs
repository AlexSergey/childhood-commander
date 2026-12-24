//! The first look at an SVG: what it holds beside its shapes, and whether what its `use` elements copy can be told.

use std::borrow::Cow;

use quick_xml::escape::{resolve_predefined_entity, unescape_with};
use quick_xml::events::BytesStart;

use super::markers::Markers;
use super::subset::{self, Declared};
use super::{NotDrawn, Seen, attributes, copied_by, local, value_of};
use crate::attributes::holds_words;
use crate::copies::named;
use crate::css::{MARKERS, Value, holds_a_file};

/// What `Look::see` says of an element, for those in it.
const IN_A_MARKER: u32 = 1;
const IN_A_STYLE: u32 = 2;

/// The attributes that are an address alone, or give one to another attribute.
const ADDRESSES: [&str; 10] = ["href", "src", "srcset", "poster", "background", "data", "to", "from", "by", "values"];

/// `value` with the references that every document knows; any other is a `&`.
pub(super) fn known(value: &str) -> Cow<'_, str> {
    unescape_with(value, |name| resolve_predefined_entity(name).or(Some("&"))).unwrap_or(Cow::Borrowed(value))
}

/// Refuses a file inside the file: an SVG would not be counted, and a style sheet may hold one.
pub(super) fn holds_no_file(text: &str, value: Value) -> Result<(), NotDrawn> {
    if holds_a_file(text, value) { Err(NotDrawn::TooMuch) } else { Ok(()) }
}

/// How a browser may read the attribute `name`.
fn value_named(name: &str) -> Value {
    let is_of_a_program = name.contains(':');
    match name {
        _ if ADDRESSES.contains(&local(name)) => Value::Address,
        "style" => Value::Css,
        _ if is_of_a_program || holds_words(name) => Value::Words,
        _ => Value::Css,
    }
}

#[derive(Default)]
pub(super) struct Look {
    declared: Declared,
    /// Whether what the `use` elements copy may be something else than what the tags say: a name holds an entity or a
    /// character that an address loses, or an address is animated.
    is_unsure: bool,
    /// Whether an attribute with an entity of the document type holds a parenthesis itself.
    calls: bool,
    /// Whether any attribute but the name of a namespace holds such an entity.
    has_entities: bool,
    markers: Markers,
    /// The text of the last `style`.
    style: String,
}

/// What was found out by the end of the file.
pub(super) struct Found {
    /// Whether every name is as it is written, and so what the `use` elements copy.
    pub(super) is_sure: bool,
    pub(super) markers: Markers,
}

impl Look {
    /// Looks at `seen`, which lies in an element that `around` was said of, and says what holds for what lies in it.
    pub(super) fn see(&mut self, around: u32, seen: &Seen<'_>) -> Result<u32, NotDrawn> {
        let is_in_a_style = around & IN_A_STYLE != 0;
        match seen {
            Seen::DocType(doctype) => self.declared = subset::check(doctype)?,
            Seen::Instruction(words) => holds_no_file(&known(words), Value::Css)?,
            // A browser joins the texts of a `style`, but not those of an element in it.
            Seen::Entity | Seen::Tag(_) if is_in_a_style => return Err(NotDrawn::TooMuch),
            Seen::Text(text) if is_in_a_style => self.style.push_str(text),
            Seen::Text(_) | Seen::Entity => {}
            Seen::Tag(tag) => return self.tag(around, tag),
        }
        Ok(around)
    }

    fn tag(&mut self, around: u32, tag: &BytesStart<'_>) -> Result<u32, NotDrawn> {
        let mut inside = around;
        let element = tag.name().0;
        match local(element) {
            "style" => {
                self.end_style()?;
                inside |= IN_A_STYLE;
            }
            "marker" => {
                self.markers.count += 1;
                inside |= IN_A_MARKER;
            }
            // What is copied may have a marker.
            "use" if around & IN_A_MARKER != 0 => {
                self.markers.has_uses = true;
                self.markers.copied.extend(copied_by(tag)?);
            }
            _ => {}
        }
        for attribute in attributes(tag) {
            let attribute = attribute?;
            let name = attribute.key.0;
            let value = value_of(&attribute);
            match &value {
                Some(value) => self.value(element, name, value)?,
                None => self.value_with_an_entity(name, &attribute.value)?,
            }
        }
        Ok(inside)
    }

    /// Looks at the `value` of the attribute `name` of an `element`.
    fn value(&mut self, element: &str, name: &str, value: &str) -> Result<(), NotDrawn> {
        holds_no_file(value, value_named(name))?;
        match local(name) {
            // No address but that of a `use` says what is copied.
            "href" if local(element) == "use" => {
                self.is_unsure |= value.contains(char::is_control) || (value.contains('#') && named(value).is_none());
            }
            "attributeName" => {
                let animated = local(value.trim());
                self.is_unsure |= matches!(animated, "href" | "id");
                self.markers.has_unsure_classes |= animated == "class";
                self.markers.is_unsure |= animated == "style" || MARKERS.contains(&animated);
            }
            _ => {}
        }
        Ok(())
    }

    /// Likewise for a value with an entity of the document type, which is not expanded.
    fn value_with_an_entity(&mut self, name: &str, value: &str) -> Result<(), NotDrawn> {
        if ADDRESSES.contains(&local(name)) {
            return Err(NotDrawn::TooMuch);
        }
        if name == "xmlns" || name.starts_with("xmlns:") {
            return Ok(());
        }
        self.has_entities = true;
        self.calls |= known(value).contains('(');
        self.is_unsure |= matches!(name, "id" | "attributeName");
        self.markers.is_unsure |= name == "attributeName";
        self.markers.has_unsure_classes |= name == "class";
        Ok(())
    }

    fn end_style(&mut self) -> Result<(), NotDrawn> {
        holds_no_file(&self.style, Value::Css)?;
        self.markers.add_sheet(&self.style);
        self.style.clear();
        Ok(())
    }

    /// The end of the file.
    pub(super) fn end(mut self) -> Result<Found, NotDrawn> {
        self.end_style()?;
        // CSS names a file by a `url()`, and nobody knows which one when a part of it is an entity.
        if self.has_entities && (self.calls || self.declared.calls) {
            return Err(NotDrawn::TooMuch);
        }
        self.markers.is_unsure |= self.declared.sets_a_marker;
        Ok(Found { is_sure: !self.is_unsure && !self.declared.gives_names, markers: self.markers })
    }
}
