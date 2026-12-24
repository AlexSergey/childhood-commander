//! A format with one attribute that stands for all it has.
//!
//! The tree builder compares each new format with those it keeps, attribute by attribute, and copies all attributes of one
//! that it opens again. A tag may have a thousand, so it gets one in their place, which says all that is asked of them.

use html5ever::{Attribute, LocalName, Prefix, QualName, local_name, ns};

/// The prefix of the attribute. The tokenizer gives none to those of a page.
const PREFIX: &str = "looks";

/// What the tree keeps of the attributes of an element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Looks {
    /// How long they are written.
    pub(crate) length: u32,
    /// The hash of the `id`.
    pub(crate) id: Option<u64>,
}

/// The attribute for a format with these `attributes`, of which `looks` is kept. `hash_of` gives the hash of the name and
/// the value of one. Two formats get the same exactly when they have the same attributes in any order.
pub(crate) fn stand_in(attributes: &[Attribute], looks: Looks, hash_of: impl Fn(&str, &str) -> u64) -> Attribute {
    let all = attributes.iter().fold(0_u64, |all, each| all.wrapping_add(hash_of(&each.name.local, &each.value)));
    let is_of_a_look = |each: &Attribute| matches!(&*each.name.local, "color" | "face" | "size");
    // The builder asks it of a `font` in a drawing, which ends the drawing when it has one of the three.
    let name = if attributes.iter().any(is_of_a_look) { local_name!("color") } else { LocalName::from(PREFIX) };
    let id = looks.id.map(|id| format!(" {id}")).unwrap_or_default();
    Attribute {
        name: QualName::new(Some(Prefix::from(PREFIX)), ns!(), name),
        value: format!("{all} {}{id}", looks.length).into(),
    }
}

/// What the attribute says when it is one that stands for others.
pub(crate) fn looks_of(attributes: &[Attribute]) -> Option<Looks> {
    let [attribute] = attributes else { return None };
    if attribute.name.prefix.as_deref() != Some(PREFIX) {
        return None;
    }
    let mut numbers = attribute.value.split(' ').skip(1);
    let length = numbers.next()?.parse().ok()?;
    Some(Looks { length, id: numbers.next().and_then(|id| id.parse().ok()) })
}
