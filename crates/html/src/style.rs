//! The text of a `style`, the one raw content that is written.

/// `text` without a `<` that could open a tag: CSS reads `\3c ` as the same character, and a browser that takes the
/// content of a `style` for markup, as inside `svg`, finds none. One before white space, `=` or a digit opens nothing in
/// any place, and a query such as `(width < 600px)` holds only with the sign itself.
///
/// So it is with a `&` that could begin a reference, which a browser reads inside `svg` and nowhere else.
pub(crate) fn without_markup(text: &str) -> String {
    let mut written = String::with_capacity(text.len());
    let mut left = text_of_the_style(text).chars().peekable();
    let mut is_escaped = false;
    while let Some(each) = left.next() {
        let is_sign = |next: &char| next.is_ascii_whitespace() || next.is_ascii_digit() || *next == '=';
        let code = match each {
            '<' if !left.peek().is_some_and(is_sign) => Some("\\3c "),
            '&' if begins_a_reference(left.clone()) => Some("\\26 "),
            _ => None,
        };
        if let Some(code) = code {
            // A backslash before the sign does what the escape does, and would take the escape's own for a character.
            if is_escaped {
                written.pop();
            }
            written.push_str(code);
        } else {
            written.push(each);
        }
        is_escaped = each == '\\' && !is_escaped;
    }
    written
}

/// Whether a `&` before `left` may begin a reference. A `#` does only before a digit or an `x`: a nested rule may name
/// an element so.
fn begins_a_reference(mut left: impl Iterator<Item = char>) -> bool {
    match left.next() {
        Some('#') => left.next().is_some_and(|next| next.is_ascii_digit() || matches!(next, 'x' | 'X')),
        next => next.is_some_and(|next| next.is_ascii_alphanumeric()),
    }
}

/// Old pages hide a style from older browsers in a comment, drawing programs write one in a `CDATA` section. CSS skips
/// the two ends of the comment, but not the first one escaped, and neither end of the section.
fn text_of_the_style(text: &str) -> &str {
    let section = text.trim_ascii_start().strip_prefix("<![CDATA[");
    let text = section.map_or(text, |text| text.trim_ascii_end().strip_suffix("]]>").unwrap_or(text));
    text.trim_ascii_start().strip_prefix("<!--").unwrap_or(text)
}
