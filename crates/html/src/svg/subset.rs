//! What the document type of an SVG declares, looked through for what would change what its `use` elements copy.

use quick_xml::escape::unescape;

use super::look::{holds_no_file, known};
use super::{FAULT, NotDrawn, local};
use crate::css::{MARKERS, Value, sets_a_marker};

/// What a document type declares.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Declared {
    /// Whether it may give an element an `id` or an address that its tag does not say, or another one.
    pub(super) gives_names: bool,
    /// Whether an entity holds a parenthesis, and so may be a part of a `url()`.
    pub(super) calls: bool,
    /// Whether it may give an element a marker, or a class or an animation, which may do so.
    pub(super) sets_a_marker: bool,
}

/// A piece of a declaration.
enum Piece<'a> {
    Bare(&'a str),
    Quoted(&'a str),
}

/// Reads `doctype`, what stands between `<!DOCTYPE` and its `>`. All of it must be understood: so the document begins
/// for a browser where it begins here. `TooMuch` for an entity that may hold an element, and for a value that holds a
/// file, or may.
pub(super) fn check(doctype: &str) -> Result<Declared, NotDrawn> {
    let mut declared = Declared::default();
    // Out of quotes a `>` would have ended it, and the one added here ends it when every quote is closed.
    let mut begin = doctype;
    if let Some(left) = up_to(doctype, '[', |_| {}) {
        begin = doctype.get(..doctype.len() - left.len() - 1).unwrap_or_default();
    }
    if up_to(&format!("{begin}>"), '>', |_| {}) != Some("") {
        return Err(FAULT);
    }
    let Some(mut left) = doctype.get(begin.len() + 1..) else { return Ok(declared) };
    loop {
        left = left.trim_start();
        left = if let Some(after) = left.strip_prefix(']') {
            return if after.trim().is_empty() { Ok(declared) } else { Err(FAULT) };
        } else if let Some(comment) = left.strip_prefix("<!--") {
            after(comment, "-->")?
        } else if let Some(instruction) = left.strip_prefix("<?") {
            let (instruction, after) = instruction.split_once("?>").ok_or(FAULT)?;
            holds_no_file(&known(instruction), Value::Css)?;
            after
        } else if let Some(name) = left.strip_prefix('%') {
            // What it stands for holds no declaration, as no entity holds a `<`.
            after(name, ";")?
        } else if let Some(declaration) = left.strip_prefix("<!") {
            let (keyword, rest) = declaration.split_once(|character: char| character.is_whitespace()).ok_or(FAULT)?;
            // The words before a value.
            let mut before = "";
            let mut refused = Ok(());
            let after = up_to(rest, '>', |piece| match (keyword, piece) {
                ("ENTITY", Piece::Quoted(value)) => {
                    if has_a_tag(value) {
                        refused = Err(NotDrawn::TooMuch);
                    }
                    let value = known(value);
                    declared.calls |= value.contains('(');
                    refused = refused.and_then(|()| holds_no_file(&value, Value::Address));
                }
                ("ATTLIST", Piece::Quoted(value)) => {
                    refused = refused.and_then(|()| check_default(before, value));
                    declared.sets_a_marker |= sets_a_marker(value);
                }
                ("ATTLIST", Piece::Bare(words)) => {
                    before = words;
                    declared.gives_names |= has_a_name(words, &["id", "href", "attributeName"]);
                    declared.sets_a_marker |=
                        has_a_name(words, &MARKERS) || has_a_name(words, &["class", "attributeName"]);
                }
                _ => {}
            })
            .ok_or(FAULT)?;
            refused?;
            after
        } else {
            return Err(FAULT);
        };
    }
}

fn after<'a>(text: &'a str, end: &str) -> Result<&'a str, NotDrawn> {
    text.split_once(end).map(|(_, after)| after).ok_or(FAULT)
}

/// Gives `see` the pieces of `text` up to the first `end` out of quotes, and what stands after it; `None` without one.
fn up_to<'a>(text: &'a str, end: char, mut see: impl FnMut(Piece<'a>)) -> Option<&'a str> {
    let mut left = text;
    loop {
        let (bare, rest) = left.split_at(left.find([end, '"', '\''])?);
        see(Piece::Bare(bare));
        let mut rest = rest.chars();
        let found = rest.next()?;
        if found == end {
            return Some(rest.as_str());
        }
        let (value, after) = rest.as_str().split_once(found)?;
        see(Piece::Quoted(value));
        left = after;
    }
}

/// Whether the `value` of an entity may hold a tag: a `<` as it is or by its number, or a `&` by its number, which
/// begins another reference once it is read.
fn has_a_tag(value: &str) -> bool {
    let is_sign = |reference: &str| {
        let number = reference.split_once(';').and_then(|(number, _)| match number.strip_prefix('x') {
            Some(digits) => u32::from_str_radix(digits, 16).ok(),
            None => number.parse().ok(),
        });
        // One that is not understood may be any.
        number.is_none_or(|number| number == u32::from('<') || number == u32::from('&'))
    };
    value.contains('<') || value.split("&#").skip(1).any(is_sign)
}

/// Refuses the default `value` of an attribute that holds a file, or an entity that may be a part of one: only the
/// names of namespaces are written so. `before`: the words before it, which end with the name and the type.
fn check_default(before: &str, value: &str) -> Result<(), NotDrawn> {
    let before = before.trim_end();
    let before = before.strip_suffix("#FIXED").unwrap_or(before).trim_end();
    let name = before.strip_suffix("CDATA").and_then(|before| before.split_whitespace().next_back());
    let is_a_namespace = name.is_some_and(|name| name == "xmlns" || name.starts_with("xmlns:"));
    if !is_a_namespace && unescape(value).is_err() {
        return Err(NotDrawn::TooMuch);
    }
    holds_no_file(&known(value), Value::Address)
}

/// Whether one of the attributes `names` is among the `words` of an `ATTLIST`: its default, its type and its
/// fixed value all change what a tag says.
fn has_a_name(words: &str, names: &[&str]) -> bool {
    words
        .split(|character: char| character.is_whitespace() || matches!(character, '(' | ')' | '|'))
        .any(|word| names.contains(&local(word)))
}
