//! What a text of CSS holds that a browser would draw: other files in its addresses, and markers.

use std::iter::Peekable;
use std::mem;
use std::str::Chars;

use crate::copies::plain;

/// The characters of a text as CSS reads them, each with whether it was escaped.
#[derive(Clone)]
struct Characters<'a>(Peekable<Chars<'a>>);

impl<'a> Characters<'a> {
    fn of(text: &'a str) -> Self {
        Self(text.chars().peekable())
    }

    /// The character whose number comes next, which one white space ends.
    fn numbered(&mut self) -> Option<char> {
        let mut number = None;
        for _ in 0..6 {
            let Some(digit) = self.0.peek().and_then(|digit| digit.to_digit(16)) else { break };
            number = Some(number.unwrap_or(0) * 16 + digit);
            self.0.next();
        }
        let number = number?;
        self.0.next_if(char::is_ascii_whitespace);
        Some(char::from_u32(number).unwrap_or(char::REPLACEMENT_CHARACTER))
    }
}

impl Iterator for Characters<'_> {
    type Item = (char, bool);

    fn next(&mut self) -> Option<(char, bool)> {
        loop {
            if self.0.next_if_eq(&'\\').is_none() {
                return self.0.next().map(|character| (character, false));
            }
            if let Some(character) = self.numbered() {
                return Some((character, true));
            }
            // An escaped line end is nothing.
            if self.0.next_if(|next| matches!(next, '\n' | '\r' | '\u{c}')).is_none() {
                return self.0.next().map(|character| (character, true));
            }
        }
    }
}

/// Whether a browser takes `character` out of an address, or may.
fn is_left_out(character: char) -> bool {
    character.is_whitespace() || character.is_control()
}

/// How much of `data:` was read.
#[derive(Default)]
struct Scheme(usize);

impl Scheme {
    /// Whether `character` ends it.
    fn ends_with(&mut self, character: char) -> bool {
        const SCHEME: [char; 5] = ['d', 'a', 't', 'a', ':'];
        let character = character.to_ascii_lowercase();
        // Only its start is a `d`, so nothing else of what was read may begin another.
        self.0 = match SCHEME.get(self.0) {
            Some(next) if *next == character => self.0 + 1,
            _ => usize::from(character == 'd'),
        };
        self.0 == SCHEME.len()
    }
}

/// Whether the type of a `data:` address, what stands before its first `;` or `,`, is one of `kinds`, by a part of its
/// name.
pub(crate) fn is_of(kind: &str, kinds: &[&str]) -> bool {
    let kind = plain(&kind.to_ascii_lowercase());
    kinds.iter().any(|name| kind.windows(name.len()).any(|part| part == name.as_bytes()))
}

/// How a browser may read a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Value {
    /// As an address, or as `Css`.
    Address,
    /// As a style sheet or a part of one, or as an instruction: an address in it begins after a quote, a parenthesis or
    /// a `=`.
    Css,
    /// As words, which nothing is loaded by.
    Words,
}

/// Whether a file of the type `kind`, in a drawing, is a picture or a font, and neither an SVG nor a style sheet. Any
/// other may be one: a browser takes a sheet of an unknown type too.
fn is_picture_or_font(kind: &str) -> bool {
    let kind = plain(&kind.to_ascii_lowercase());
    let holds = |part: &[u8]| kind.windows(part.len()).any(|found| found == part);
    let is_allowed = kind.starts_with(b"image/")
        || kind.starts_with(b"font/")
        || (kind.starts_with(b"application/") && holds(b"font"))
        || kind == b"application/octet-stream";
    is_allowed && !holds(b"svg") && !holds(b"css")
}

/// Whether `text`, read as `value`, may bring a file along by a `data:` address that is neither a picture nor a font.
/// An SVG and a style sheet are looked for everywhere, in a comment and in words too, however they are written.
pub(crate) fn holds_a_file(text: &str, value: Value) -> bool {
    let mut scheme = Scheme::default();
    // The last character before the scheme.
    let (mut before, mut last) = (None, None);
    // The type of the address that is read, and whether a browser may read it as one.
    let mut kind: Option<(String, bool)> = None;
    let is_file =
        |kind: &Option<(String, bool)>| {
            kind.as_ref().is_some_and(|(kind, is_address)| {
                if *is_address { !is_picture_or_font(kind) } else { is_of(kind, &["svg", "css"]) }
            })
        };
    for (character, _) in Characters::of(text).filter(|(character, _)| !is_left_out(*character)) {
        let is_of_a_type = character.is_ascii_alphanumeric() || "!#$%&*+-.^_`|~/".contains(character);
        if !is_of_a_type {
            if is_file(&kind) {
                return true;
            }
            kind = None;
        }
        if let Some((kind, _)) = &mut kind {
            kind.push(character);
        }
        if character.eq_ignore_ascii_case(&'d') {
            before = last;
        }
        last = Some(character);
        if scheme.ends_with(character) {
            let begins_one = before.map_or(value == Value::Address, |before| "\"'(=".contains(before));
            kind = Some((String::new(), begins_one && value != Value::Words));
        }
    }
    is_file(&kind)
}

/// The `data:` addresses that a browser may find in `text` of CSS, each as it reads it. `None` in the place of one when
/// they are longer together than `text`: they lie in each other then, which no style needs, and to read them would take
/// long.
pub(crate) fn data_addresses(text: &str) -> impl Iterator<Item = Option<String>> {
    let mut characters = Characters::of(text);
    let mut scheme = Scheme::default();
    // The last character before the scheme: an address begins right after a quote or a parenthesis.
    let (mut before, mut last) = (None, None);
    // No character is longer than its escape but the one that stands for a wrong number.
    let mut left = 3 * text.len();
    std::iter::from_fn(move || {
        while let Some((character, is_escaped)) = characters.next() {
            if is_left_out(character) {
                continue;
            }
            if character.eq_ignore_ascii_case(&'d') {
                before = last;
            }
            last = Some((character, is_escaped));
            if !scheme.ends_with(character) {
                continue;
            }
            let end = match before {
                Some((quote @ ('"' | '\''), false)) => quote,
                Some(('(', false)) => ')',
                _ => continue,
            };
            let mut address = String::from("data:");
            for (character, is_escaped) in characters.clone() {
                if character == end && !is_escaped {
                    break;
                }
                if address.len() > left {
                    left = 0;
                    return Some(None);
                }
                address.push(character);
            }
            left = left.saturating_sub(address.len());
            return Some(Some(address));
        }
        None
    })
}

/// The properties that draw a marker at the points of a line.
pub(crate) const MARKERS: [&str; 4] = ["marker", "marker-start", "marker-mid", "marker-end"];

/// Whether `character` may stand in a name of CSS.
fn is_of_a_name(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '-' | '_')
}

/// Whether `text` of CSS may draw a marker: it gives one of `MARKERS` another value than `none`, or it holds an escape,
/// which may hide one.
pub(crate) fn sets_a_marker(text: &str) -> bool {
    if text.contains('\\') {
        return true;
    }
    let text = text.to_ascii_lowercase();
    let mut parts = text.split("marker");
    let mut before = parts.next().and_then(|part| part.chars().next_back());
    parts.any(|after| {
        let next = after.chars().next_back().or(Some('r'));
        let before = mem::replace(&mut before, next);
        let is_a_part = before.is_some_and(|before| is_of_a_name(before) || matches!(before, '.' | '#'));
        let after = ["-start", "-mid", "-end"].iter().find_map(|end| after.strip_prefix(end)).unwrap_or(after);
        if is_a_part || after.starts_with(is_of_a_name) {
            return false;
        }
        let after = after.trim_start();
        let Some(value) = after.strip_prefix(':') else { return after.starts_with("/*") };
        let after = value.trim_start().strip_prefix("none").map(str::trim_start);
        !after.is_some_and(|after| after.is_empty() || after.starts_with([';', '}', '!']))
    })
}

/// The classes that `sheet` gives a marker to. `None` when they are not sure, or when something else than a class gets
/// one: only a sheet of plain rules is read, without an `@` and without an escape.
pub(crate) fn classes_with_a_marker(sheet: &str) -> Option<Vec<&str>> {
    let sheet = sheet.trim();
    let sheet = sheet.strip_prefix("<!--").unwrap_or(sheet);
    let sheet = sheet.strip_suffix("-->").unwrap_or(sheet);
    if !sets_a_marker(sheet) {
        return Some(Vec::new());
    }
    if sheet.contains(['@', '\\', '[', ']']) {
        return None;
    }
    let mut classes = Vec::new();
    let mut left = sheet;
    loop {
        left = after_comments(left)?;
        if left.is_empty() {
            return Some(classes);
        }
        let (selectors, rest) = left.split_once('{')?;
        let (is_set, after) = block(rest)?;
        left = after;
        if !is_set {
            // What it is for matters not, but it must end where it does for a browser.
            if selectors.contains(['}', ';', '"', '\'', '(', ')']) || selectors.contains("/*") {
                return None;
            }
            continue;
        }
        for selector in selectors.split(',') {
            let class = selector.trim().strip_prefix('.')?;
            if class.is_empty() || !class.chars().all(is_of_a_name) {
                return None;
            }
            classes.push(class);
        }
    }
}

/// `text` from its first word that is no comment on.
fn after_comments(text: &str) -> Option<&str> {
    let mut left = text.trim_start();
    while let Some(comment) = left.strip_prefix("/*") {
        left = comment.split_once("*/")?.1.trim_start();
    }
    Some(left)
}

/// Whether the declarations that `text` begins with set a marker, and what stands after their `}`. `None` when a
/// browser may see another end: in a string, a comment or an address a `}` ends nothing.
fn block(text: &str) -> Option<(bool, &str)> {
    let mut left = text;
    loop {
        let (_, found) = left.split_at_checked(left.find(['}', '{', '(', ')', '"', '\'', '/'])?)?;
        let mut rest = found.chars();
        left = match rest.next()? {
            '}' => {
                let declarations = text.get(..text.len() - found.len())?;
                return Some((sets_a_marker(declarations), rest.as_str()));
            }
            quote @ ('"' | '\'') => after_string(rest.as_str(), quote)?,
            '(' => {
                let inside = rest.as_str().trim_start();
                let quote = inside.chars().next().filter(|first| matches!(first, '"' | '\''));
                let inside = match quote {
                    Some(quote) => after_string(inside.get(1..)?, quote)?,
                    None => inside,
                };
                let (inside, after) = inside.split_once(')')?;
                if inside.contains(['{', '}', '(', '"', '\'']) || inside.contains("/*") {
                    return None;
                }
                after
            }
            '/' if rest.as_str().starts_with('*') => rest.as_str().get(1..)?.split_once("*/")?.1,
            '/' => rest.as_str(),
            _ => return None,
        };
    }
}

/// What stands after the string that `text` is in; `None` when a line ends in it, which ends it in another way.
fn after_string(text: &str, quote: char) -> Option<&str> {
    let (string, after) = text.split_once(quote)?;
    (!string.contains(['\n', '\r', '\u{c}'])).then_some(after)
}

/// Whether an attribute `name` with this `value` draws a marker.
pub(crate) fn is_a_marker(name: &str, value: &str) -> bool {
    match name {
        "style" => sets_a_marker(value),
        _ => MARKERS.contains(&name) && !value.trim().eq_ignore_ascii_case("none"),
    }
}
