//! The document made of the parser's events, by one loop with a stack of our own.

use std::collections::HashMap;

use commander_core::{Align, Block, Document, DocumentItem, Inline, InlineStyle, OutlineItem};
use pulldown_cmark::{Alignment, CodeBlockKind, Event, LinkType, Options, Parser, Tag as Markup, TagEnd};

use crate::Read;
use crate::anchors::Anchors;
use crate::html::{Piece, Pieces, Tag};
use crate::limits::{MARKDOWN_BLOCKS, MARKDOWN_DEPTH, MARKDOWN_INLINES};

/// In `Builder::starts`: the parser began something that was not made.
const NOT_MADE: usize = usize::MAX;

/// Reads `text` up to the limits; what is open there is closed.
pub(crate) fn build(text: &str) -> Read {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_FOOTNOTES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut builder = Builder::default();
    for event in Parser::new_ext(text, options) {
        builder.take(event);
        if builder.is_cut {
            break;
        }
    }
    builder.close_to(0);
    let document =
        Document { front_matter: Vec::new(), blocks: builder.blocks, outline: builder.outline, cut: builder.is_cut };
    Read { document, links: builder.links, images: builder.images }
}

/// Something that is open.
enum Frame {
    Quote {
        blocks: Vec<Block>,
    },
    Item {
        task: Option<bool>,
        blocks: Vec<Block>,
    },
    Footnote {
        label: String,
        blocks: Vec<Block>,
    },
    Details {
        summary: Vec<Inline>,
        blocks: Vec<Block>,
    },
    List {
        start: Option<u64>,
        items: Vec<DocumentItem>,
    },
    Table {
        align: Vec<Align>,
        head: Vec<Vec<Inline>>,
        rows: Vec<Vec<Vec<Inline>>>,
    },
    Row {
        is_head: bool,
        cells: Vec<Vec<Inline>>,
    },
    Code {
        language: Option<String>,
        text: String,
    },
    Heading {
        level: u8,
        inlines: Vec<Inline>,
    },
    /// `is_ours`: the text came without a paragraph, so it ends where the next block begins.
    Paragraph {
        is_ours: bool,
        inlines: Vec<Inline>,
    },
    Cell {
        inlines: Vec<Inline>,
    },
    Summary {
        inlines: Vec<Inline>,
    },
    /// `is_raw`: from a tag of HTML, which may be left open.
    Styled {
        is_raw: bool,
        style: InlineStyle,
        inlines: Vec<Inline>,
    },
    Link {
        link: u32,
        inlines: Vec<Inline>,
    },
    Image {
        address: String,
        alt: String,
    },
}

impl Frame {
    fn blocks(&mut self) -> Option<&mut Vec<Block>> {
        match self {
            Self::Quote { blocks }
            | Self::Item { blocks, .. }
            | Self::Footnote { blocks, .. }
            | Self::Details { blocks, .. } => Some(blocks),
            _ => None,
        }
    }

    fn inlines(&mut self) -> Option<&mut Vec<Inline>> {
        match self {
            Self::Heading { inlines, .. }
            | Self::Paragraph { inlines, .. }
            | Self::Cell { inlines }
            | Self::Summary { inlines }
            | Self::Styled { inlines, .. }
            | Self::Link { inlines, .. } => Some(inlines),
            _ => None,
        }
    }

    /// Whether it stands in a line.
    fn is_inline(&self) -> bool {
        matches!(self, Self::Styled { .. } | Self::Link { .. })
    }

    /// Whether it counts for `MARKDOWN_DEPTH`.
    fn is_deep(&self) -> bool {
        matches!(
            self,
            Self::Quote { .. }
                | Self::List { .. }
                | Self::Details { .. }
                | Self::Footnote { .. }
                | Self::Styled { .. }
                | Self::Link { .. }
        )
    }

    /// The tag of HTML it was made by, whose end closes it.
    fn tag(&self) -> Option<Tag> {
        match self {
            Self::Styled { is_raw: true, style: InlineStyle::Sub, .. } => Some(Tag::Sub),
            Self::Styled { is_raw: true, style: InlineStyle::Sup, .. } => Some(Tag::Sup),
            Self::Styled { is_raw: true, style: InlineStyle::Key, .. } => Some(Tag::Key),
            Self::Summary { .. } => Some(Tag::Summary),
            Self::Details { .. } => Some(Tag::Details),
            _ => None,
        }
    }

    /// Whether the next block ends it: no event of the parser does.
    fn ends_by_itself(&self) -> bool {
        matches!(self, Self::Paragraph { is_ours: true, .. } | Self::Styled { is_raw: true, .. } | Self::Summary { .. })
    }
}

#[derive(Default)]
struct Builder {
    stack: Vec<Frame>,
    /// The blocks at the top that are done.
    blocks: Vec<Block>,
    outline: Vec<OutlineItem>,
    links: Vec<String>,
    images: Vec<String>,
    anchors: Anchors,
    /// The height of the stack before each thing the parser began, or `NOT_MADE`.
    starts: Vec<usize>,
    depth: usize,
    block_count: usize,
    inline_count: usize,
    /// How many of each raw tag were left out as too deep since the depth was reached: so many of its end tags are left
    /// out too.
    left_out: HashMap<Tag, usize>,
    /// The lines of the HTML block that is open.
    html: String,
    is_cut: bool,
}

impl Builder {
    fn take(&mut self, event: Event<'_>) {
        match event {
            Event::Start(Markup::HtmlBlock) => self.end_paragraph(),
            Event::End(TagEnd::HtmlBlock) => {
                let html = std::mem::take(&mut self.html);
                self.raw(&html);
            }
            Event::Html(line) => self.html.push_str(&line),
            Event::InlineHtml(html) => self.raw(&html),
            Event::Start(markup) => {
                let start = self.start(markup);
                self.starts.push(start);
            }
            Event::End(end) => self.end(end),
            Event::Text(text) | Event::InlineMath(text) | Event::DisplayMath(text) => self.text(&text),
            Event::Code(text) => self.leaf(Inline::Code { text: text.into_string() }),
            Event::SoftBreak => self.text(" "),
            Event::HardBreak => self.leaf(Inline::Break),
            Event::FootnoteReference(label) => self.leaf(Inline::FootnoteRef { label: label.into_string() }),
            Event::Rule => {
                self.end_paragraph();
                if self.count_block() {
                    self.push_block(Block::Rule);
                }
            }
            Event::TaskListMarker(is_done) => self.mark_task(is_done),
        }
    }

    /// Marks the item that was just begun, alone or with its paragraph; none when it was not made.
    fn mark_task(&mut self, is_done: bool) {
        for start in self.starts.iter().rev().take(2) {
            if let Some(Frame::Item { task, .. }) = self.stack.get_mut(*start) {
                *task = Some(is_done);
                return;
            }
        }
    }

    /// Begins what the parser began: the height of the stack before it, or `NOT_MADE`.
    fn start(&mut self, markup: Markup<'_>) -> usize {
        match markup {
            Markup::Emphasis => self.start_style(InlineStyle::Emphasis),
            Markup::Strong => self.start_style(InlineStyle::Strong),
            Markup::Strikethrough => self.start_style(InlineStyle::Strikethrough),
            Markup::Link { link_type, dest_url, .. } => {
                let is_mail = link_type == LinkType::Email;
                self.start_link(if is_mail { format!("mailto:{dest_url}") } else { dest_url.into_string() })
            }
            Markup::Image { dest_url, .. } => self.start_image(dest_url.into_string()),
            Markup::TableCell => self.open(Frame::Cell { inlines: Vec::new() }),
            Markup::TableHead => self.open(Frame::Row { is_head: true, cells: Vec::new() }),
            block => {
                self.end_paragraph();
                self.start_block(block)
            }
        }
    }

    fn start_block(&mut self, markup: Markup<'_>) -> usize {
        let frame = match markup {
            Markup::Paragraph => Frame::Paragraph { is_ours: false, inlines: Vec::new() },
            Markup::Heading { level, .. } => Frame::Heading { level: level as u8, inlines: Vec::new() },
            Markup::BlockQuote(_) => Frame::Quote { blocks: Vec::new() },
            Markup::CodeBlock(kind) => Frame::Code { language: language_of(&kind), text: String::new() },
            Markup::List(start) => Frame::List { start, items: Vec::new() },
            // An item of a list that was not made goes on in what holds the list.
            Markup::Item if matches!(self.stack.last(), Some(Frame::List { .. })) => {
                Frame::Item { task: None, blocks: Vec::new() }
            }
            Markup::FootnoteDefinition(label) => Frame::Footnote { label: label.into_string(), blocks: Vec::new() },
            Markup::Table(align) => {
                Frame::Table { align: align.into_iter().map(align_of).collect(), head: Vec::new(), rows: Vec::new() }
            }
            Markup::TableRow => Frame::Row { is_head: false, cells: Vec::new() },
            _ => return NOT_MADE,
        };
        if (frame.is_deep() && self.depth == MARKDOWN_DEPTH) || !self.count_block() {
            return NOT_MADE;
        }
        self.open(frame)
    }

    fn end(&mut self, end: TagEnd) {
        let start = self.starts.pop().unwrap_or(NOT_MADE);
        if start != NOT_MADE {
            self.close_to(start);
        } else if !matches!(
            end,
            TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough | TagEnd::Link | TagEnd::Image
        ) {
            self.end_paragraph();
        }
    }

    /// Opens `frame`; the height of the stack before it.
    fn open(&mut self, frame: Frame) -> usize {
        self.depth += usize::from(frame.is_deep());
        self.stack.push(frame);
        self.stack.len() - 1
    }

    fn start_style(&mut self, style: InlineStyle) -> usize {
        self.start_inline(|| Frame::Styled { is_raw: false, style, inlines: Vec::new() })
    }

    fn start_link(&mut self, address: String) -> usize {
        let is_in_link = self
            .stack
            .iter()
            .rev()
            .take_while(|frame| frame.is_inline())
            .any(|frame| matches!(frame, Frame::Link { .. }));
        if is_in_link {
            return NOT_MADE;
        }
        let link = number(self.links.len());
        let start = self.start_inline(|| Frame::Link { link, inlines: Vec::new() });
        if start != NOT_MADE {
            self.links.push(address);
        }
        start
    }

    /// Opens an inline that holds others, unless it is too deep or in the words of an image.
    fn start_inline(&mut self, frame: impl FnOnce() -> Frame) -> usize {
        if self.is_in_image() || self.depth == MARKDOWN_DEPTH || !self.make_room() || !self.count_inline() {
            return NOT_MADE;
        }
        self.open(frame())
    }

    fn start_image(&mut self, address: String) -> usize {
        if self.is_in_image() || !self.make_room() || !self.count_inline() {
            return NOT_MADE;
        }
        self.images.push(address);
        self.open(Frame::Image { address: (self.images.len() - 1).to_string(), alt: String::new() })
    }

    fn is_in_image(&self) -> bool {
        matches!(self.stack.last(), Some(Frame::Image { .. }))
    }

    /// Makes a paragraph for a text that comes without one; whether an inline has a place now.
    fn make_room(&mut self) -> bool {
        if self.stack.last_mut().is_some_and(|frame| frame.inlines().is_some()) {
            return true;
        }
        let is_counted = self.count_block();
        if is_counted {
            self.open(Frame::Paragraph { is_ours: true, inlines: Vec::new() });
        }
        is_counted
    }

    fn text(&mut self, text: &str) {
        match self.stack.last_mut() {
            Some(Frame::Code { text: code, .. }) => return code.push_str(text),
            Some(Frame::Image { alt, .. }) => return alt.push_str(text),
            _ => {}
        }
        if text.is_empty() || !self.make_room() {
            return;
        }
        if let Some(Inline::Text { text: before }) = self.last_inline() {
            before.push_str(text);
        } else if self.count_inline() {
            self.push_inline(Inline::Text { text: text.to_owned() });
        }
    }

    /// An inline that holds no other. Of one in the words of an image its text is left.
    fn leaf(&mut self, inline: Inline) {
        if let Some(Frame::Image { alt, .. }) = self.stack.last_mut() {
            match inline {
                Inline::Code { text } => alt.push_str(&text),
                Inline::Break => alt.push(' '),
                _ => {}
            }
        } else if self.make_room() && self.count_inline() {
            self.push_inline(inline);
        }
    }

    /// HTML as it is written: a tag of an inline, or a whole block.
    fn raw(&mut self, html: &str) {
        for piece in Pieces::new(html) {
            match piece {
                Piece::Text { text } => self.raw_text(text),
                Piece::Start { tag, written } => self.start_tag(tag, written),
                Piece::End { tag } => self.end_tag(tag),
            }
            if self.is_cut {
                return;
            }
        }
    }

    fn raw_text(&mut self, text: &str) {
        let line = text.replace('\n', " ");
        let begins = self.stack.last_mut().is_none_or(|frame| frame.blocks().is_some());
        self.text(if begins { line.trim_start_matches(is_space) } else { &line });
    }

    fn start_tag(&mut self, tag: Tag, written: &str) {
        if self.is_in_image() {
            if tag == Tag::Break {
                self.leaf(Inline::Break);
            }
            return;
        }
        match tag {
            Tag::Break => self.leaf(Inline::Break),
            Tag::Sub => self.start_raw_style(tag, InlineStyle::Sub),
            Tag::Sup => self.start_raw_style(tag, InlineStyle::Sup),
            Tag::Key => self.start_raw_style(tag, InlineStyle::Key),
            Tag::Details => self.start_details(written),
            Tag::Summary => {
                let can_have_one = matches!(
                    self.stack.last(),
                    Some(Frame::Details { summary, blocks }) if summary.is_empty() && blocks.is_empty()
                );
                if can_have_one {
                    self.open(Frame::Summary { inlines: Vec::new() });
                } else if !self.left_out.contains_key(&Tag::Details) {
                    self.raw_text(written);
                }
            }
        }
    }

    fn start_raw_style(&mut self, tag: Tag, style: InlineStyle) {
        if self.depth == MARKDOWN_DEPTH {
            *self.left_out.entry(tag).or_default() += 1;
        } else {
            self.start_inline(|| Frame::Styled { is_raw: true, style, inlines: Vec::new() });
        }
    }

    /// `details` is a block: it ends the paragraph it is in. Where no block can stand its tag is text.
    fn start_details(&mut self, written: &str) {
        let holder =
            self.stack.iter().rposition(|frame| !frame.ends_by_itself() && !matches!(frame, Frame::Paragraph { .. }));
        let has_place = holder.and_then(|at| self.stack.get_mut(at)).is_none_or(|frame| frame.blocks().is_some());
        if !has_place {
            return self.raw_text(written);
        }
        let height = holder.map_or(0, |at| at + 1);
        self.close_to(height);
        // The parser has yet to end the paragraph that ended here; the `details` goes on after that.
        if let Some(start) = self.starts.last_mut().filter(|start| **start >= height) {
            *start = NOT_MADE;
        }
        if self.depth == MARKDOWN_DEPTH {
            *self.left_out.entry(Tag::Details).or_default() += 1;
        } else if self.count_block() {
            self.open(Frame::Details { summary: Vec::new(), blocks: Vec::new() });
        }
    }

    /// Closes what `tag` ends, with what was left open in it; an end without its start is dropped. It never closes what
    /// the parser will end, but for the paragraph in which a `details` ends.
    fn end_tag(&mut self, tag: Tag) {
        if let Some(left_out) = self.left_out.get_mut(&tag).filter(|left_out| **left_out > 0) {
            *left_out -= 1;
            return;
        }
        let is_ended = |frame: &Frame| frame.tag() == Some(tag);
        let is_passed = |frame: &Frame| match tag {
            Tag::Details => frame.ends_by_itself() || matches!(frame, Frame::Paragraph { .. }),
            _ => matches!(frame, Frame::Styled { is_raw: true, .. }),
        };
        let start = self.stack.iter().rposition(|frame| !is_passed(frame) || is_ended(frame));
        if let Some(start) = start.filter(|&at| self.stack.get(at).is_some_and(is_ended)) {
            self.close_to(start);
        }
    }

    /// Ends what the next block ends.
    fn end_paragraph(&mut self) {
        while self.stack.last().is_some_and(Frame::ends_by_itself) {
            self.close();
        }
    }

    fn close_to(&mut self, height: usize) {
        while self.stack.len() > height {
            self.close();
        }
    }

    /// Takes the last frame off the stack and gives what it holds to the one below it.
    fn close(&mut self) {
        let Some(frame) = self.stack.pop() else {
            return;
        };
        if frame.is_deep() {
            self.depth -= 1;
            self.left_out.clear();
        }
        match frame {
            Frame::Quote { blocks } => self.push_block(Block::Quote { blocks }),
            Frame::Footnote { label, blocks } => self.push_block(Block::Footnote { label, blocks }),
            Frame::Details { summary, blocks } => self.push_block(Block::Details { summary, blocks }),
            Frame::List { start, items } => self.push_block(Block::List { start, items }),
            Frame::Item { task, blocks } => {
                if let Some(Frame::List { items, .. }) = self.stack.last_mut() {
                    items.push(DocumentItem { task, blocks });
                }
            }
            Frame::Table { mut align, head, rows } => {
                align.truncate(head.len());
                self.push_block(Block::Table { align, head, rows });
            }
            Frame::Row { is_head, cells } => match self.stack.last_mut() {
                Some(Frame::Table { head, .. }) if is_head => *head = cells,
                Some(Frame::Table { rows, .. }) => rows.push(cells),
                _ => {}
            },
            Frame::Code { language, mut text } => {
                if text.ends_with('\n') {
                    text.pop();
                }
                self.push_block(Block::Code { language, text });
            }
            Frame::Heading { level, inlines } => self.push_heading(level, inlines),
            Frame::Paragraph { is_ours, mut inlines } => {
                if is_ours {
                    trim(&mut inlines);
                }
                // One of a comment alone says nothing.
                if !inlines.is_empty() {
                    self.push_block(Block::Paragraph { inlines });
                }
            }
            Frame::Cell { inlines } => {
                if inlines.is_empty() && !self.count_inline() {
                    return;
                }
                if let Some(Frame::Row { cells, .. }) = self.stack.last_mut() {
                    cells.push(inlines);
                }
            }
            Frame::Summary { mut inlines } => {
                trim(&mut inlines);
                if let Some(Frame::Details { summary, .. }) = self.stack.last_mut() {
                    *summary = inlines;
                }
            }
            Frame::Styled { style, inlines, .. } => self.push_inline(Inline::Styled { style, inlines }),
            Frame::Link { link, inlines } => self.push_inline(Inline::Link { link, here: None, inlines }),
            Frame::Image { address, alt } => self.push_inline(Inline::Image { address: Some(address), alt }),
        }
    }

    fn push_heading(&mut self, level: u8, inlines: Vec<Inline>) {
        let mut text = String::new();
        plain_text(&inlines, &mut text);
        let text = text.trim();
        let anchor = self.anchors.name(text);
        if !text.is_empty() {
            // Where the block goes that is open at the top, or the heading itself.
            let block = number(self.blocks.len());
            self.outline.push(OutlineItem { level, text: text.to_owned(), block });
        }
        self.push_block(Block::Heading { level, inlines, anchor });
    }

    fn push_block(&mut self, block: Block) {
        self.stack.last_mut().and_then(Frame::blocks).unwrap_or(&mut self.blocks).push(block);
    }

    fn push_inline(&mut self, inline: Inline) {
        if let Some(inlines) = self.stack.last_mut().and_then(Frame::inlines) {
            inlines.push(inline);
        }
    }

    fn last_inline(&mut self) -> Option<&mut Inline> {
        self.stack.last_mut()?.inlines()?.last_mut()
    }

    /// Counts a block, an item or a row; `false`, and the reading ends, when there are too many.
    fn count_block(&mut self) -> bool {
        self.is_cut |= self.block_count == MARKDOWN_BLOCKS;
        self.block_count += 1;
        !self.is_cut
    }

    /// As `count_block`, of an inline or an empty cell.
    fn count_inline(&mut self) -> bool {
        self.is_cut |= self.inline_count == MARKDOWN_INLINES;
        self.inline_count += 1;
        !self.is_cut
    }
}

/// The first word after the fence, up to a comma.
fn language_of(kind: &CodeBlockKind<'_>) -> Option<String> {
    match kind {
        CodeBlockKind::Indented => None,
        CodeBlockKind::Fenced(info) => info
            .split(|each: char| each.is_whitespace() || each == ',')
            .next()
            .filter(|word| !word.is_empty())
            .map(str::to_owned),
    }
}

fn align_of(align: Alignment) -> Align {
    match align {
        Alignment::None => Align::None,
        Alignment::Left => Align::Left,
        Alignment::Center => Align::Centre,
        Alignment::Right => Align::Right,
    }
}

/// `count` as the number of the next; none comes near the end of an `u32`.
fn number(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

fn is_space(each: char) -> bool {
    matches!(each, ' ' | '\t')
}

/// Takes the white space off the ends of `inlines`; a no-break space stays, as someone wrote it.
fn trim(inlines: &mut Vec<Inline>) {
    if let Some(Inline::Text { text }) = inlines.last_mut() {
        text.truncate(text.trim_end_matches(is_space).len());
        if text.is_empty() {
            inlines.pop();
        }
    }
    if let Some(Inline::Text { text }) = inlines.first_mut() {
        *text = text.trim_start_matches(is_space).to_owned();
        if text.is_empty() {
            inlines.remove(0);
        }
    }
}

/// Adds what `inlines` say, without styles, to `text`. They are at most `MARKDOWN_DEPTH` deep.
fn plain_text(inlines: &[Inline], text: &mut String) {
    for inline in inlines {
        match inline {
            Inline::Text { text: said } | Inline::Code { text: said } | Inline::Image { alt: said, .. } => {
                text.push_str(said);
            }
            Inline::Break => text.push(' '),
            Inline::Styled { inlines, .. } | Inline::Link { inlines, .. } => plain_text(inlines, text),
            Inline::FootnoteRef { .. } => {}
        }
    }
}
