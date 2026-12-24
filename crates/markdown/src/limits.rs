//! How much of a text is read. A call of the parser cannot be stopped, so its input is bounded before it runs.

/// The largest Markdown file shown as a document, in bytes; `read_markdown` is given no more.
pub const MARKDOWN_LIMIT: u64 = 8 * 1024 * 1024;
/// The most blocks, list items and table rows of a document.
pub const MARKDOWN_BLOCKS: usize = 20_000;
/// The most inlines of a document, the empty cells of its tables counted.
pub const MARKDOWN_INLINES: usize = 200_000;
/// How many quotes, lists, details, footnotes, styles and links may be one in another; a deeper one is not made.
pub const MARKDOWN_DEPTH: usize = 32;
/// The most steps the parser may take from line to line through the quotes and lists that are open: each line costs it as
/// many as are, though it stands in none of them.
pub const MARKDOWN_NESTING: usize = 50_000_000;

/// The part of `text`, whose lines end with `\n`, that the parser is given, and whether that is not all of it.
pub(crate) fn readable(text: &str) -> (&str, bool) {
    let mut open = 0;
    let mut steps = 0;
    let mut after_empty = true;
    let mut end = 0;
    for line in text.split_inclusive('\n') {
        let start = end;
        end += line.len();
        let is_empty = line.bytes().all(|each| matches!(each, b' ' | b'\t' | b'\n'));
        // An empty line closes no list, and the line after it only those it is not indented for. A line that follows
        // another may belong to its paragraph and leave everything open.
        let reached = if is_empty { 0 } else { reach_of(line) };
        steps += open.max(reached);
        if steps > MARKDOWN_NESTING {
            return (text.split_at(start).0, true);
        }
        open = if after_empty && !is_empty { reached } else { open.max(reached) };
        after_empty = is_empty;
    }
    (text, false)
}

/// At least as many quotes and lists as `line` stands in or opens: each takes a `>`, a column of white space or the end of
/// the line. After the name of a footnote, which may hold anything, the whole line is counted.
fn reach_of(line: &str) -> usize {
    let mut reach = 1;
    let mut in_name = false;
    for (at, each) in line.bytes().enumerate() {
        reach += match each {
            b' ' | b'>' => 1,
            b'\t' => 4,
            b':' if in_name => 1,
            b'[' if line.as_bytes().get(at + 1) == Some(&b'^') => {
                in_name = true;
                0
            }
            b'-' | b'+' | b'*' | b'.' | b')' | b'0'..=b'9' => 0,
            _ if in_name => 0,
            _ => break,
        };
    }
    reach
}
