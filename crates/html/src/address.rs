//! Where an address leads, judged as widely as any browser may read it.

/// Where an address, or any value that a browser could take for one, leads; the later, the worse.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Leads {
    /// It has no scheme and names no host.
    Inside,
    /// `data:image/`.
    Picture,
    /// A scheme that is none of the others.
    Elsewhere,
    /// `data` that is no picture.
    Data,
    /// `javascript`, `vbscript`.
    Script,
    /// `http`, `https`, or a host without a scheme.
    Web,
}

/// A browser takes some control characters and white space out of an address before it reads it; here all are, and both
/// slashes are one, so nothing that it may find is missed.
pub(crate) fn leads(value: &str) -> Leads {
    let mut left = value.chars().filter(|each| !each.is_control() && !each.is_whitespace());
    let is_slash = |each: Option<char>| matches!(each, Some('/' | '\\'));
    let mut start = left.clone();
    if is_slash(start.next()) && is_slash(start.next()) {
        return Leads::Web;
    }
    let mut scheme = String::new();
    loop {
        match left.next() {
            Some(':') if !scheme.is_empty() => break,
            Some(each) if each.is_ascii_alphabetic() => scheme.push(each.to_ascii_lowercase()),
            Some(each) if !scheme.is_empty() && (each.is_ascii_digit() || matches!(each, '+' | '.' | '-')) => {
                scheme.push(each);
            }
            _ => return Leads::Inside,
        }
    }
    match scheme.as_str() {
        "http" | "https" => Leads::Web,
        "javascript" | "vbscript" => Leads::Script,
        "data" if left.map(|each| each.to_ascii_lowercase()).take(6).eq("image/".chars()) => Leads::Picture,
        "data" => Leads::Data,
        _ => Leads::Elsewhere,
    }
}

/// Where the worst picture of a `srcset` leads. Split wherever a browser may split it, and
/// more often, so no address is missed.
pub(crate) fn set_leads(value: &str) -> Leads {
    value.split([' ', '\t', '\n', '\r', '\u{c}', ',']).map(leads).max().unwrap_or(Leads::Inside)
}
