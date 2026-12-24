//! What an address written in a shown file means: the one reader for a document, a page and a followed link. The file is
//! untrusted, so what is not clearly one of the three things that may be followed is refused.

use std::borrow::Cow;
use std::ffi::OsStr;
use std::fmt;
use std::net::Ipv6Addr;
use std::path::{Component, Path, PathBuf};

use icu_normalizer::ComposingNormalizerBorrowed;
use idna::AsciiDenyList;

/// The longest address that is read, in bytes; a longer one is `Refused`.
pub const ADDRESS_LENGTH: usize = 2_048;

/// What an address written in a shown file means.
#[derive(Clone, PartialEq, Eq)]
pub enum Address {
    /// This very page, at `fragment` (empty: its top).
    Here {
        /// The name of the place, its escapes decoded; as it is written when they cannot be.
        fragment: String,
    },
    /// A file of the root. It is a wish, not a check: who opens it still resolves it and refuses a link that leads out.
    Inside {
        /// Relative to the root, made of plain names, one at least.
        path: PathBuf,
        /// The place in that file, as `Here::fragment`.
        fragment: Option<String>,
    },
    /// `http`, `https` or `mailto`, as it is written; a `mailto` without the headers that attach a file.
    Web {
        /// The whole address.
        address: String,
    },
    /// Anything else.
    Refused,
}

/// Prints the kind and the lengths, never an address: it is the content of a file.
impl fmt::Debug for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Here { fragment } => f.debug_struct("Here").field("fragment", &fragment.len()).finish(),
            Self::Inside { path, fragment } => f
                .debug_struct("Inside")
                .field("path", &path.as_os_str().len())
                .field("fragment", &fragment.as_ref().map(String::len))
                .finish(),
            Self::Web { address } => f.debug_struct("Web").field("address", &address.len()).finish(),
            Self::Refused => f.write_str("Refused"),
        }
    }
}

/// What `text` leads to from `page`, the file shown, relative to its root. Pure; the first rule that fits decides.
#[must_use]
pub fn read_address(page: &Path, text: &str) -> Address {
    // A browser takes no other white space away: any other is a part of the name.
    let text = text.trim_ascii();
    if text.len() > ADDRESS_LENGTH || text.chars().any(is_control) {
        return Address::Refused;
    }
    if text.is_empty() {
        return Address::Here { fragment: String::new() };
    }
    let (before, fragment) = match text.split_once('#') {
        Some((before, fragment)) => (before, Some(fragment)),
        None => (text, None),
    };
    let path = before.split_once('?').map_or(before, |(path, _)| path);
    if path.contains('\\') {
        return Address::Refused;
    }
    if let ("", Some(fragment)) = (before, fragment) {
        return Address::Here { fragment: fragment_of(fragment) };
    }
    if path.starts_with('/') {
        return Address::Refused;
    }
    if scheme_of(text).is_some() {
        let address = without_attachments(text);
        return match scheme_of(&address) {
            Some((scheme, rest)) if leads_to_the_web(scheme, rest) => Address::Web { address: address.into_owned() },
            _ => Address::Refused,
        };
    }
    match path_from(page, path) {
        Some(path) => Address::Inside { path, fragment: fragment.map(fragment_of) },
        None => Address::Refused,
    }
}

/// Whether the browser may be given `text` as it is: what `read_address` calls `Web`, without white space at its ends.
/// The adapter of `Desktop` asks it again.
#[must_use]
pub fn is_web_address(text: &str) -> bool {
    matches!(read_address(Path::new(""), text), Address::Web { address } if address == text)
}

/// The hosts of `address` that are not written in ASCII, in the ASCII form in which they are asked for, so that a letter
/// that passes for another one is seen: the host of `http` and `https`, those of everyone a `mailto` goes to. Each is
/// named once, at its first place.
#[must_use]
pub fn ascii_hosts(address: &str) -> Vec<String> {
    let hosts = match scheme_of(address) {
        Some((_, rest)) if is_mail_address(address) => mail_hosts(rest),
        Some((_, rest)) => web_host(rest).map(|host| vec![name_of_host(host).to_owned()]),
        None => None,
    };
    let mut named = Vec::new();
    for host in hosts.unwrap_or_default().iter().filter(|host| !host.is_ascii()).filter_map(|host| ascii_form(host)) {
        if !named.contains(&host) {
            named.push(host);
        }
    }
    named
}

/// Whether `address` is one of `mailto`: the mail program opens it, and no browser.
#[must_use]
pub fn is_mail_address(address: &str) -> bool {
    scheme_of(address).is_some_and(|(scheme, _)| scheme.eq_ignore_ascii_case("mailto"))
}

/// The headers of a `mailto` by which some mail programs attach a file of this Mac.
const ATTACHMENTS: [&str; 2] = ["attach", "attachment"];

/// `address`, a `mailto` without its `ATTACHMENTS`, any other as it is. A header after a `#` counts too: a mail program
/// may know of no fragment.
fn without_attachments(address: &str) -> Cow<'_, str> {
    let Some((to, headers)) = address.split_once('?').filter(|_| is_mail_address(address)) else {
        return Cow::Borrowed(address);
    };
    let attaches = |header: &str| {
        let name = decoded(header.split_once('=').map_or(header, |(name, _)| name)).unwrap_or_default();
        ATTACHMENTS.iter().any(|each| name.trim().eq_ignore_ascii_case(each))
    };
    if !headers.split('&').any(attaches) {
        return Cow::Borrowed(address);
    }
    let left: Vec<&str> = headers.split('&').filter(|header| !attaches(header)).collect();
    Cow::Owned(if left.is_empty() { to.to_owned() } else { format!("{to}?{}", left.join("&")) })
}

/// A control character, a line or paragraph separator, or one that turns the direction of the text.
fn is_control(each: char) -> bool {
    each.is_control()
        || matches!(each, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// The scheme of `text` and what follows its colon.
fn scheme_of(text: &str) -> Option<(&str, &str)> {
    let (scheme, rest) = text.split_once(':')?;
    let is_scheme = scheme.starts_with(|first: char| first.is_ascii_alphabetic())
        && scheme.chars().all(|each| each.is_ascii_alphanumeric() || matches!(each, '+' | '.' | '-'));
    is_scheme.then_some((scheme, rest))
}

/// A character that takes no place where it is drawn, so that the question could not show it. The two joiners are not
/// among them: words of some languages, and pictures of a few characters, are written with them. Nor are the variation
/// selectors, which `has_unseen` looks at with what stands beside them.
fn is_unseen(each: char) -> bool {
    matches!(
        each,
        '\u{ad}'
            | '\u{34f}'
            | '\u{115f}'
            | '\u{1160}'
            | '\u{17b4}'
            | '\u{17b5}'
            | '\u{180b}'..='\u{180f}'
            | '\u{200b}'
            | '\u{2060}'..='\u{206f}'
            | '\u{3164}'
            | '\u{feff}'
            | '\u{ffa0}'
            | '\u{fff0}'..='\u{fffb}'
            | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0000}'..='\u{e0fff}'
    )
}

/// Whether `text` holds a character that the question could not show: one of `is_unseen`, or a variation selector that
/// is not that of an emoji.
fn has_unseen(text: &str) -> bool {
    let mut before = None;
    let mut left = text.chars().peekable();
    while let Some(each) = left.next() {
        if is_unseen(each) || (is_selector(each) && !is_of_emoji(each, before, left.peek().copied())) {
            return true;
        }
        before = Some(each);
    }
    false
}

/// A variation selector: it changes how the character before it is drawn, and is not seen itself.
fn is_selector(each: char) -> bool {
    matches!(each, '\u{fe00}'..='\u{fe0f}')
}

/// Whether `selector` chooses between the text and the picture of the character `before` it: a sign that has both, or a
/// digit that the sign of a key follows.
fn is_of_emoji(selector: char, before: Option<char>, after: Option<char>) -> bool {
    let has_both = |each: char| {
        matches!(
            each,
            '\u{a9}'
                | '\u{ae}'
                | '\u{203c}'
                | '\u{2049}'
                | '\u{2122}'
                | '\u{2139}'
                | '\u{2194}'..='\u{21aa}'
                | '\u{231a}'..='\u{23ff}'
                | '\u{24c2}'
                | '\u{25aa}'..='\u{25fe}'
                | '\u{2600}'..='\u{27bf}'
                | '\u{2934}'..='\u{2935}'
                | '\u{2b05}'..='\u{2b55}'
                | '\u{3030}'
                | '\u{303d}'
                | '\u{3297}'
                | '\u{3299}'
                | '\u{1f000}'..='\u{1faff}'
        )
    };
    let is_key = |each: char| (each.is_ascii_digit() || matches!(each, '#' | '*')) && after == Some('\u{20e3}');
    matches!(selector, '\u{fe0e}' | '\u{fe0f}') && before.is_some_and(|each| has_both(each) || is_key(each))
}

fn leads_to_the_web(scheme: &str, rest: &str) -> bool {
    if has_unseen(rest) {
        return false;
    }
    if scheme.eq_ignore_ascii_case("mailto") {
        return !rest.is_empty()
            && !has_escaped_line_end(rest)
            && mail_hosts(rest).is_some_and(|hosts| hosts.iter().all(|host| is_mail_host(host)));
    }
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return false;
    }
    web_host(rest).is_some_and(is_host)
}

/// What stands between `//` and the path.
fn web_host(rest: &str) -> Option<&str> {
    let rest = rest.strip_prefix("//")?;
    rest.get(..rest.find(['/', '?', '#']).unwrap_or(rest.len()))
}

/// `host` without its port; not for an IPv6 one.
fn name_of_host(host: &str) -> &str {
    host.split_once(':').map_or(host, |(name, _)| name)
}

/// The hosts of everyone a `mailto` goes to, its escapes decoded: those before the headers and those of `to`, `cc`
/// and `bcc`. `None` when one of these cannot be decoded, holds a character that is not as it looks or has something
/// else after a host than the next one.
fn mail_hosts(rest: &str) -> Option<Vec<String>> {
    let rest = rest.split_once('#').map_or(rest, |(rest, _)| rest);
    let (to, headers) = rest.split_once('?').unwrap_or((rest, ""));
    let mut hosts = Vec::new();
    let mut read = |people: &str| {
        let people = decoded(people)?;
        if people.chars().any(is_not_as_it_looks) {
            return None;
        }
        let ends = |each: char| !each.is_alphanumeric() && each.is_ascii() && !matches!(each, '-' | '.' | '_');
        for after in people.split('@').skip(1) {
            let (host, rest) = after.split_at(after.find(ends).unwrap_or(after.len()));
            // Another name would be read past, as in `a@b.example[c.example]`.
            if !rest.is_empty() && !rest.starts_with([',', ';', '>', ' ', '(', '"']) {
                return None;
            }
            hosts.push(host.to_owned());
        }
        Some(())
    };
    read(to)?;
    for header in headers.split('&') {
        let (name, people) = header.split_once('=').unwrap_or((header, ""));
        let is_people = |name: String| ["to", "cc", "bcc"].iter().any(|each| name.eq_ignore_ascii_case(each));
        if decoded(name).is_some_and(is_people) {
            read(people)?;
        }
    }
    Some(hosts)
}

/// The longest host that is not ASCII, in characters, and the longest ASCII form of one: no name server knows a longer
/// one, and the question shows it whole.
const HOST_LENGTH: usize = 253;

/// The name that is asked for in the place of `host`, as a browser makes it; `None` for one that is no name.
fn ascii_form(host: &str) -> Option<String> {
    if host.chars().count() > HOST_LENGTH {
        return None;
    }
    let form = idna::domain_to_ascii_cow(host.as_bytes(), AsciiDenyList::URL).ok()?;
    (form.len() <= HOST_LENGTH).then(|| Cow::into_owned(form))
}

fn has_ascii_form(host: &str) -> bool {
    host.is_ascii() || ascii_form(host).is_some_and(|host| !host.is_empty())
}

/// Whether mail can go to `host`: it is empty where something else than a name stands after the `@`.
fn is_mail_host(host: &str) -> bool {
    host.chars().any(char::is_alphanumeric) && has_ascii_form(host)
}

/// Whether `text` holds the escape of a line end or a NUL: a mail program may read one as the start of another header.
fn has_escaped_line_end(text: &str) -> bool {
    text.split('%')
        .skip(1)
        .filter_map(|rest| rest.get(..2))
        .any(|escape| ["0a", "0d", "00"].iter().any(|refused| escape.eq_ignore_ascii_case(refused)))
}

/// Whether `text`, what stands between `//` and the path, is a host with or without a port: no user's name, no escape,
/// and no character that a browser reads as another one.
fn is_host(text: &str) -> bool {
    if let Some(rest) = text.strip_prefix('[') {
        return rest.split_once(']').is_some_and(|(host, port)| {
            host.parse::<Ipv6Addr>().is_ok() && (port.is_empty() || port.strip_prefix(':').is_some_and(is_port))
        });
    }
    let (host, port) = text.split_once(':').unwrap_or((text, ""));
    let is_allowed = |each: char| {
        if each.is_ascii() {
            each.is_ascii_alphanumeric() || matches!(each, '-' | '.' | '_')
        } else {
            !is_not_as_it_looks(each)
        }
    };
    host.chars().all(is_allowed) && host.chars().any(char::is_alphanumeric) && has_ascii_form(host) && is_port(port)
}

/// At most five digits: a port may be left empty.
fn is_port(text: &str) -> bool {
    text.len() <= 5 && text.bytes().all(|each| each.is_ascii_digit())
}

/// Whether `each`, in the part of an address that says where it leads, is not seen, is a sign that passes for a slash or
/// a dot, or is read by a browser as an ASCII character: `／` as `/`, `＠` as `@`.
fn is_not_as_it_looks(each: char) -> bool {
    if each.is_ascii() {
        return false;
    }
    let is_blank = each.is_whitespace() || is_unseen(each) || is_selector(each);
    // The signs from the general punctuation to the arrows, and those of the Chinese and Japanese punctuation.
    let is_sign = matches!(each, '\u{2000}'..='\u{2bff}' | '\u{3000}'..='\u{3004}' | '\u{3008}'..='\u{3020}');
    is_blank
        || is_sign
        || ComposingNormalizerBorrowed::new_nfkc()
            .normalize(each.encode_utf8(&mut [0; 4]))
            .bytes()
            .any(|byte| byte.is_ascii())
}

/// The file that `text` names from the folder of `page`; `None` when it leaves the root, names nothing or holds what no
/// name should.
fn path_from(page: &Path, text: &str) -> Option<PathBuf> {
    if text.is_empty() {
        return None;
    }
    let folder = page.parent().unwrap_or(Path::new(""));
    let mut names = Vec::new();
    for part in folder.components() {
        match part {
            Component::Normal(name) => names.push(name.to_owned()),
            _ => return None,
        }
    }
    for part in text.split('/') {
        match decoded(part)?.as_str() {
            "." => {}
            // An empty part is one that a `..` after it takes away, as a browser reads it.
            ".." => {
                names.pop()?;
            }
            // Some file systems leave white space and dots at the end of a name out, so `.. ` may be `..` to them.
            name if !name.is_empty() && name.chars().all(|each| each == '.' || each.is_whitespace()) => return None,
            name if name.contains(['/', '\\']) || name.chars().any(is_control) => return None,
            name => names.push(OsStr::new(name).to_owned()),
        }
    }
    // `a//b` is `a/b` to the system.
    names.retain(|name| !name.is_empty());
    (!names.is_empty()).then(|| names.iter().collect())
}

/// The name of a place: it opens nothing, so one that cannot be decoded stays as it is written.
fn fragment_of(text: &str) -> String {
    decoded(text).filter(|fragment| !fragment.chars().any(is_control)).unwrap_or_else(|| text.to_owned())
}

/// `text` with its percent escapes decoded once; `None` when one is broken or they are not UTF-8.
fn decoded(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut left = text.bytes();
    while let Some(byte) = left.next() {
        bytes.push(if byte == b'%' { hex(left.next()?)? * 16 + hex(left.next()?)? } else { byte });
    }
    String::from_utf8(bytes).ok()
}

fn hex(digit: u8) -> Option<u8> {
    char::from(digit).to_digit(16).and_then(|digit| u8::try_from(digit).ok())
}

#[cfg(test)]
mod tests;
