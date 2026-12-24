//! The marks of the page: every character that could start or end one is escaped.

use html5ever::Attribute;

/// Writes `text` between two tags.
pub(crate) fn text(html: &mut String, text: &str) {
    escaped(html, text, |each| matches!(each, '&' | '<' | '>' | '\r'));
}

pub(crate) fn start_tag(html: &mut String, name: &str, attributes: &[Attribute], ends_itself: bool) {
    html.push('<');
    html.push_str(name);
    for attribute in attributes {
        html.push(' ');
        html.push_str(&attribute.name.local);
        html.push_str("=\"");
        escaped(html, &attribute.value, |each| matches!(each, '&' | '"' | '<' | '>' | '\r'));
        html.push('"');
    }
    html.push_str(if ends_itself { "/>" } else { ">" });
}

pub(crate) fn end_tag(html: &mut String, name: &str) {
    html.push_str("</");
    html.push_str(name);
    html.push('>');
}

/// A `\r` is here only by its reference: written as it is, it would be read as a line end.
fn escaped(html: &mut String, text: &str, is_mark: impl Fn(char) -> bool) {
    for piece in text.split_inclusive(&is_mark) {
        let mark = piece.chars().next_back().filter(|each| is_mark(*each));
        html.push_str(mark.map_or(piece, |mark| piece.strip_suffix(mark).unwrap_or(piece)));
        html.push_str(match mark {
            Some('&') => "&amp;",
            Some('"') => "&quot;",
            Some('<') => "&lt;",
            Some('>') => "&gt;",
            Some(_) => "&#13;",
            None => "",
        });
    }
}
