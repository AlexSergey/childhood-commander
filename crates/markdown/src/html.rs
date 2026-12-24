//! A small reader of single tags. It knows seven names; anything else is text, as it is written, and a comment is nothing.

/// The tags that become nodes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Tag {
    Break,
    Sub,
    Sup,
    Key,
    Details,
    Summary,
}

/// A part of raw HTML.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Piece<'a> {
    Start { tag: Tag, written: &'a str },
    End { tag: Tag },
    Text { text: &'a str },
}

/// Reads HTML from its start. Every tag it does not know is text, attributes and all.
pub(crate) struct Pieces<'a> {
    left: &'a str,
    /// No comment ends in what is left, so none is looked for again.
    never_ends: bool,
}

impl<'a> Pieces<'a> {
    pub(crate) fn new(html: &'a str) -> Self {
        Self { left: html, never_ends: false }
    }

    fn take(&mut self, length: usize) -> &'a str {
        let (taken, left) = self.left.split_at(length);
        self.left = left;
        taken
    }

    /// The length of the comment that is next. One that does not end is no comment: it would hide the rest of the text.
    fn comment(&mut self) -> Option<usize> {
        let inside = self.left.strip_prefix("<!--")?;
        for short in [">", "->"] {
            if inside.starts_with(short) {
                return Some(4 + short.len());
            }
        }
        if self.never_ends {
            return None;
        }
        let end = inside.find("-->").map(|end| 4 + end + 3);
        self.never_ends = end.is_none();
        end
    }
}

impl<'a> Iterator for Pieces<'a> {
    type Item = Piece<'a>;

    fn next(&mut self) -> Option<Piece<'a>> {
        while let Some(comment) = self.comment() {
            self.take(comment);
        }
        if self.left.is_empty() {
            return None;
        }
        if let Some(length) = tag_length(self.left) {
            let written = self.take(length);
            return Some(match known(written) {
                Some((tag, false)) => Piece::Start { tag, written },
                Some((tag, true)) => Piece::End { tag },
                None => Piece::Text { text: written },
            });
        }
        let end = self.left.bytes().skip(1).position(|each| each == b'<').map_or(self.left.len(), |end| end + 1);
        Some(Piece::Text { text: self.take(end) })
    }
}

/// The length of the tag at the start of `text`: `<` or `</`, a name, and all up to the `>` that is not between quotes. A
/// `<` before it ends the try, so that no part of a text is gone through more than three times.
fn tag_length(text: &str) -> Option<usize> {
    let name = text.strip_prefix("</").or_else(|| text.strip_prefix('<'))?;
    if !name.starts_with(|first: char| first.is_ascii_alphabetic()) {
        return None;
    }
    let mut quote = None;
    for (at, each) in text.bytes().enumerate().skip(1) {
        match (quote, each) {
            (None, b'>') => return Some(at + 1),
            (None, b'<') => return None,
            (None, b'"' | b'\'') => quote = Some(each),
            (Some(open), _) if open == each => quote = None,
            _ => {}
        }
    }
    None
}

/// The tag that `written` is, and whether it is an end.
fn known(written: &str) -> Option<(Tag, bool)> {
    let inside = written.strip_prefix('<')?;
    let (inside, is_end) = inside.strip_prefix('/').map_or((inside, false), |inside| (inside, true));
    let name = inside.split(|each: char| each.is_ascii_whitespace() || matches!(each, '/' | '>')).next()?;
    let tag = match name.to_ascii_lowercase().as_str() {
        "br" => Tag::Break,
        "sub" => Tag::Sub,
        "sup" => Tag::Sup,
        "kbd" => Tag::Key,
        "details" => Tag::Details,
        "summary" => Tag::Summary,
        _ => return None,
    };
    Some((tag, is_end))
}
