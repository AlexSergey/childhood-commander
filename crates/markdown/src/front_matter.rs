//! The names and values between two lines of `---` at the start of a text.
//!
//! The parser's own reading of them is off: it looks for them at every line of dashes, through the rest of the text each
//! time, and would take what stands between two rules out of the document.

/// The most pairs that are kept.
const PAIRS: usize = 100;
const FENCE: &str = "---";
/// What ends the pairs beside a second `FENCE`.
const END: &str = "...";

/// A text with the pairs at its start taken off.
pub(crate) struct FrontMatter<'a> {
    pub(crate) pairs: Vec<[String; 2]>,
    /// Whether there were more than `PAIRS`.
    pub(crate) is_cut: bool,
    /// The text after them; all of it when it begins with none.
    pub(crate) body: &'a str,
}

/// Reads the pairs at the start of `text`, whose lines end with `\n`. A heading after an empty line tells that the text is
/// a document between two rules, whose first line only looks like a pair; it is a comment when a pair follows it at once
/// and no line of plain words stands between it and the end.
pub(crate) fn split(text: &str) -> FrontMatter<'_> {
    let mut pairs: Vec<[String; 2]> = Vec::new();
    let mut names = 0;
    let mut read = 0;
    let mut after_empty = false;
    let mut after_heading = false;
    let mut awaits_pair = false;
    for (at, line) in text.split_inclusive('\n').enumerate() {
        read += line.len();
        let line = line.trim_end();
        match at {
            0 if line == FENCE => continue,
            0 => break,
            _ if matches!(line, FENCE | END) && names > 0 && !awaits_pair => {
                return FrontMatter { pairs, is_cut: names > PAIRS, body: text.split_at(read).1 };
            }
            _ => {}
        }
        let pair = pair(line);
        if after_empty && is_heading(line) {
            after_heading = true;
            awaits_pair = true;
        } else if after_heading {
            let goes_on =
                line.starts_with('#') || (!awaits_pair && (line.is_empty() || line.starts_with([' ', '\t', '-'])));
            if pair.is_none() && !goes_on {
                break;
            }
            awaits_pair &= pair.is_none();
        }
        after_empty = line.is_empty();
        if let Some((name, value)) = pair {
            names += 1;
            if names <= PAIRS {
                pairs.push([name.to_owned(), unquoted(value).to_owned()]);
            }
        } else if names == 0 {
            break;
        } else if let Some([_, value]) = pairs.last_mut().filter(|_| names <= PAIRS) {
            let more = line.trim_start();
            if !value.is_empty() && !more.is_empty() {
                value.push(' ');
            }
            value.push_str(more);
        }
    }
    FrontMatter { pairs: Vec::new(), is_cut: false, body: text }
}

/// One to six `#` with white space or nothing after them.
fn is_heading(line: &str) -> bool {
    let text = line.trim_start_matches('#');
    matches!(line.len() - text.len(), 1..=6) && (text.is_empty() || text.starts_with([' ', '\t']))
}

/// `name: value`, not indented: what is belongs to the name above it.
fn pair(line: &str) -> Option<(&str, &str)> {
    if line.starts_with(|first: char| first.is_whitespace() || matches!(first, '-' | '#')) {
        return None;
    }
    let (name, value) = line.split_once(": ").or_else(|| line.strip_suffix(':').map(|name| (name, "")))?;
    let name = name.trim_end();
    (!name.is_empty()).then_some((name, value.trim()))
}

fn unquoted(value: &str) -> &str {
    ['"', '\''].iter().find_map(|&quote| value.strip_prefix(quote)?.strip_suffix(quote)).unwrap_or(value)
}
