//! What becomes of an attribute.

use std::path::Path;

use commander_core::{Address, read_address};
use html5ever::Attribute;

use crate::address::{Leads, leads, set_leads};
use crate::copies::named;

/// What becomes of an attribute of a tag that is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// It is written as it is.
    Kept,
    /// It is not written.
    Dropped,
    /// Not written: it runs a script.
    Script,
    /// Not written: it loads a picture from the web.
    RemotePicture,
    /// Where a click leads: `read_address` tells what is written.
    Link,
}

/// What a `link` asks for.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum StyleSheet<'a> {
    /// No style sheet, or more than one.
    No,
    /// One that is not in the page's folder.
    Remote,
    Inside {
        href: &'a str,
        media: Option<&'a str>,
        title: Option<&'a str>,
    },
}

/// Never written, whatever their value. `attributionsrc` asks an address when the tag is read or pressed,
/// `shadowrootadoptedstylesheets` names style sheets.
const NEVER: [&str; 15] = [
    "srcdoc",
    "ping",
    "target",
    "formaction",
    "action",
    "download",
    "nonce",
    "integrity",
    "crossorigin",
    "manifest",
    "xml:base",
    "http-equiv",
    "attributionsrc",
    "imagesrcset",
    "shadowrootadoptedstylesheets",
];

/// Those that hold words, a name or a style, or an address that is compared and never asked for. No browser loads or
/// runs what they hold, so it may look like anything.
const WORDS: [&str; 21] = [
    "abbr",
    "alt",
    "class",
    "content",
    "exportparts",
    "for",
    "headers",
    "id",
    "label",
    "list",
    "name",
    "part",
    "placeholder",
    "requiredextensions",
    "requiredfeatures",
    "slot",
    "style",
    "summary",
    "title",
    "value",
    "xmlns",
];

/// The tags whose `href` is a picture of the page, not a link.
const PICTURES_BY_HREF: [&str; 3] = ["cursor", "feimage", "image"];

/// The tags of SVG whose `href` is a part of the picture, a way or a font. Some browsers take it from another file,
/// which nobody has made safe: what `use` names there becomes a part of the page, with its links.
const PARTS_BY_HREF: [&str; 11] = [
    "color-profile",
    "filter",
    "font-face-uri",
    "glyphref",
    "lineargradient",
    "mpath",
    "pattern",
    "radialgradient",
    "textpath",
    "tref",
    "use",
];

/// Whether `name` can be written as the name of a tag.
pub(crate) fn is_tag_name(name: &str) -> bool {
    name.starts_with(|first: char| first.is_ascii_lowercase())
        && name.bytes().all(|each| each.is_ascii_lowercase() || each.is_ascii_digit() || each == b'-')
}

fn is_attribute_name(name: &str) -> bool {
    name.starts_with(|first: char| first.is_ascii_lowercase() || first == '_')
        && name
            .bytes()
            .all(|each| each.is_ascii_lowercase() || each.is_ascii_digit() || matches!(each, b'_' | b'.' | b':' | b'-'))
}

/// Whether the attribute `name` holds what no browser loads, unless it is a style.
pub(crate) fn holds_words(name: &str) -> bool {
    WORDS.contains(&name) || ["aria-", "data-", "xmlns:"].iter().any(|start| name.starts_with(start))
}

/// What becomes of the attribute `name` of a `tag`. One that no list knows is taken for an address.
pub(crate) fn judge(tag: &str, name: &str, value: &str) -> Verdict {
    if name.starts_with("on") {
        return Verdict::Script;
    }
    if holds_words(name) && is_attribute_name(name) {
        return Verdict::Kept;
    }
    let leads = if name == "srcset" { set_leads(value) } else { leads(value) };
    if leads == Leads::Script {
        return Verdict::Script;
    }
    let is_link = matches!(name, "href" | "xlink:href");
    if !is_attribute_name(name) || NEVER.contains(&name) || (name.ends_with(":href") && !is_link) {
        return Verdict::Dropped;
    }
    let is_part = is_link && PARTS_BY_HREF.contains(&tag);
    if is_part && leads != Leads::Web {
        let is_here = matches!(read_address(Path::new(""), value), Address::Here { .. });
        let is_counted = tag != "use" || named(value).is_some();
        return if is_here && is_counted { Verdict::Kept } else { Verdict::Dropped };
    }
    let is_picture = match name {
        "src" => !matches!(tag, "audio" | "bgsound" | "source" | "track" | "video"),
        "href" | "xlink:href" if is_part => tag == "use",
        "href" | "xlink:href" if !PICTURES_BY_HREF.contains(&tag) => return Verdict::Link,
        "srcset" | "poster" | "background" | "lowsrc" | "dynsrc" | "href" | "xlink:href" => true,
        _ => false,
    };
    let may_hold_a_picture = match name {
        "src" => matches!(tag, "img" | "input" | "source"),
        "srcset" => true,
        _ => is_link && tag == "image",
    };
    match leads {
        Leads::Inside => Verdict::Kept,
        Leads::Picture if may_hold_a_picture => Verdict::Kept,
        Leads::Web if is_picture => Verdict::RemotePicture,
        _ => Verdict::Dropped,
    }
}

fn value_of<'a>(attributes: &'a [Attribute], name: &str) -> Option<&'a str> {
    attributes.iter().find(|each| &*each.name.local == name).map(|each| &*each.value)
}

/// What the `link` with these attributes asks for.
pub(crate) fn style_sheet(attributes: &[Attribute]) -> StyleSheet<'_> {
    let mut words = value_of(attributes, "rel").unwrap_or_default().split_ascii_whitespace();
    if !words.next().is_some_and(|word| word.eq_ignore_ascii_case("stylesheet")) || words.next().is_some() {
        return StyleSheet::No;
    }
    let Some(href) = value_of(attributes, "href") else { return StyleSheet::No };
    if value_of(attributes, "disabled").is_some() {
        return StyleSheet::No;
    }
    if leads(href) != Leads::Inside {
        return StyleSheet::Remote;
    }
    let media = value_of(attributes, "media").filter(|media| judge("link", "media", media) == Verdict::Kept);
    // Of the sheets with a title a browser uses those of the first one.
    StyleSheet::Inside { href, media, title: value_of(attributes, "title") }
}

/// Whether a tag with these attributes names a film or a sound.
pub(crate) fn has_a_source(attributes: &[Attribute]) -> bool {
    value_of(attributes, "src").is_some_and(|address| !address.trim_ascii().is_empty())
}

/// What a `meta` with these attributes says of the width and the scale of the page, when it says nothing else.
pub(crate) fn viewport(attributes: &[Attribute]) -> Option<&str> {
    let is_plain = |each: char| each.is_ascii_alphanumeric() || matches!(each, ' ' | ',' | ';' | '=' | '.' | '-' | '_');
    value_of(attributes, "name").filter(|name| name.eq_ignore_ascii_case("viewport"))?;
    value_of(attributes, "content").filter(|content| content.chars().all(is_plain))
}
