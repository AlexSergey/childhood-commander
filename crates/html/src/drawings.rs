//! The SVGs that a page or a style sheet holds in its own addresses: a browser draws them as it draws a file, so
//! `check_svg` judges them too.

use crate::attributes::holds_words;
use crate::copies::decoded;
use crate::css::{data_addresses, is_of};
use crate::measure::PAGE_COPIES;
use crate::svg::copied;

/// What the SVGs of a page or a style sheet copy, together: a hundred of them that are each just not too much would be.
#[derive(Debug, Default)]
pub(crate) struct Drawings {
    copied: u64,
}

/// Whether a browser may be given the style sheet `text`: not when it holds an SVG in a `data:` address that
/// `check_svg` refuses or that is not surely decoded, or several that copy too much together. Pure. It takes as long as
/// `text` is, which the caller limits.
pub fn check_style(text: &str) -> bool {
    Drawings::default().take_style(text)
}

impl Drawings {
    /// Whether the attribute `name` may be written with this `value`.
    pub(crate) fn take(&mut self, name: &str, value: &str) -> bool {
        match name {
            "style" => self.take_style(value),
            "srcset" => self.take_set(value),
            _ if holds_words(name) => true,
            _ => self.take_address(value) && self.take_style(value),
        }
    }

    /// Whether `text` of CSS may be written.
    pub(crate) fn take_style(&mut self, text: &str) -> bool {
        data_addresses(text).all(|address| address.is_some_and(|address| self.take_address(&address)))
    }

    /// Whether a `srcset` may be written. An address in it ends at a white space, and begins after one or a comma.
    fn take_set(&mut self, set: &str) -> bool {
        // Those that lie in each other would take long.
        let mut left = 2 * set.len();
        set.split_ascii_whitespace().all(|part| {
            let mut rest = Some(part);
            while let Some(address) = rest {
                if address.get(..5).is_some_and(|scheme| scheme.eq_ignore_ascii_case("data:")) {
                    let Some(after) = left.checked_sub(address.len()) else { return false };
                    left = after;
                    if !self.take_address(address.trim_end_matches(',')) {
                        return false;
                    }
                }
                rest = address.split_once(',').map(|(_, rest)| rest);
            }
            true
        })
    }

    /// Whether `address` may be written: it is no SVG, or one that may be drawn with those before it.
    fn take_address(&mut self, address: &str) -> bool {
        let address = address.trim_start_matches(|each: char| each.is_whitespace() || each.is_control());
        let is_line_end = |each: char| matches!(each, '\t' | '\n' | '\r');
        let Some((scheme, rest)) = address.split_once(':') else { return true };
        let Some((head, body)) = rest.split_once(',') else { return true };
        let head: String = head.chars().filter(|each| !each.is_whitespace() && !each.is_control()).collect();
        let (kind, parameters) = head.split_once(';').unwrap_or((&head, ""));
        if !scheme.replace(is_line_end, "").eq_ignore_ascii_case("data") || !is_of(kind, &["svg"]) {
            return true;
        }
        let Some(svg) = text_of(&parameters.to_ascii_lowercase(), &body.replace(is_line_end, "")) else { return false };
        let Ok(copied) = copied(&svg) else { return false };
        self.copied = self.copied.saturating_add(copied);
        self.copied <= PAGE_COPIES
    }
}

/// The SVG that stands as `body` after the `parameters` of its address. `None` when a browser may read another one, or
/// none.
fn text_of(parameters: &str, body: &str) -> Option<String> {
    let mut parameters: Vec<&str> = parameters.split(';').collect();
    let is_in_base64 = parameters.pop_if(|last| *last == "base64").is_some();
    let bytes = decoded(body);
    let text = String::from_utf8(if is_in_base64 { from_base64(&bytes)? } else { bytes }).ok()?;
    let is_sure = |encoding: &str| {
        let as_ascii = ["us-ascii", "ascii", "iso-8859-", "windows-125"];
        matches!(encoding, "utf-8" | "utf8")
            || (text.is_ascii() && as_ascii.iter().any(|alike| encoding.starts_with(alike)))
    };
    let mut charsets = parameters.iter().filter_map(|each| each.strip_prefix("charset="));
    let is_read = !parameters.iter().any(|each| each.contains("base64"))
        && charsets.all(|charset| is_sure(charset.trim_matches(['"', '\''])))
        && !text.contains('\0')
        && match text.trim_start_matches(['\u{feff}', ' ']).strip_prefix("<?xml") {
            Some(declaration) => is_sure(&declared_encoding(declaration)?),
            None => true,
        };
    is_read.then_some(text)
}

/// The encoding that an XML declaration names, or the one it stands for without a name; `None` when that is not sure.
fn declared_encoding(declaration: &str) -> Option<String> {
    let (declaration, _) = declaration.split_once("?>")?;
    let mut parts = declaration.split("encoding");
    let _version = parts.next();
    let Some(named) = parts.next() else { return Some("utf-8".to_owned()) };
    let quoted = named.trim_start().strip_prefix('=')?.trim_start();
    let quote = quoted.chars().next().filter(|quote| matches!(quote, '"' | '\''))?;
    let encoding = quoted.split(quote).nth(1)?.to_ascii_lowercase();
    parts.next().is_none().then_some(encoding)
}

/// The bytes that the digits `text` stand for, in either alphabet, with or without the signs that fill it up.
fn from_base64(text: &[u8]) -> Option<Vec<u8>> {
    let digits = text.trim_ascii_end();
    let digits = digits.strip_suffix(b"=").map_or(digits, |digits| digits.strip_suffix(b"=").unwrap_or(digits));
    let mut bytes = Vec::with_capacity(digits.len() / 4 * 3 + 2);
    let (mut bits, mut count) = (0_u32, 0);
    for digit in digits.iter().filter(|digit| !digit.is_ascii_whitespace()) {
        let value = match digit {
            b'A'..=b'Z' => digit - b'A',
            b'a'..=b'z' => digit - b'a' + 26,
            b'0'..=b'9' => digit - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };
        bits = bits << 6 | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.push(u8::try_from(bits >> count & 0xff).ok()?);
        }
    }
    // Six bits alone are no byte.
    (count < 6).then_some(bytes)
}
