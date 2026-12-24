//! What a browser makes of the page that was written: how deep it is, and how many elements there are that nobody wrote.
//!
//! Each token that is written goes to the parser's own tree builder, which follows the rules of the HTML standard as
//! browsers do. Of the tree only the shape is kept, to refuse a page and to tell what lies in a marker.

use std::cell::{Cell, RefCell};

use html5ever::interface::Tracer;
use html5ever::tokenizer::{Tag, TagKind, Token, TokenSink, TokenSinkResult};
use html5ever::tree_builder::{TreeBuilder, TreeBuilderOpts};
use html5ever::{expanded_name, local_name, ns};

use crate::TooDeep;
use crate::tree::{Element, Tree, Walls, weight_of};

/// The deepest nesting of elements.
pub const PAGE_DEPTH: usize = 512;

/// The most elements that a browser may make of a page beside those written, such as formats that it opens again, and the
/// most by copying what `use` elements name. An element counts once more for each 1 000 bytes of its tag, and in a copy
/// for each 50 of its text.
pub const PAGE_COPIES: u64 = 100_000;

/// The most the tree builder keeps in its two lists, and so looks through at a tag: the open elements and the formats,
/// each at most as many as the page may be deep, with the document, `html`, `body` and the `head`.
const KEPT: usize = 2 * PAGE_DEPTH + 4;

/// The most `marquee` of a page, closed ones too: each moves as long as the page is shown, and 3 000 leave a browser no
/// time for anything else.
const RUNNING_TEXTS: usize = 512;

/// The most elements it may look at for all the tags together, or a page of 16 MiB that keeps many would take a minute.
const LOOKS: usize = 400_000_000;

/// The elements that say how a text looks, which a browser opens again.
const FORMATS: [&str; 14] =
    ["a", "b", "big", "code", "em", "font", "i", "nobr", "s", "small", "strike", "strong", "tt", "u"];

/// Those that end a `select` in a table, to an older browser.
const PARTS_OF_A_TABLE: [&str; 8] = ["caption", "table", "tbody", "td", "tfoot", "th", "thead", "tr"];

/// The elements of SVG with a capital letter in their name, as it is written in HTML.
#[rustfmt::skip]
const SVG_NAMES: [&str; 37] = [
    "altglyph", "altglyphdef", "altglyphitem", "animatecolor", "animatemotion", "animatetransform", "clippath",
    "feblend", "fecolormatrix", "fecomponenttransfer", "fecomposite", "feconvolvematrix", "fediffuselighting",
    "fedisplacementmap", "fedistantlight", "fedropshadow", "feflood", "fefunca", "fefuncb", "fefuncg", "fefuncr",
    "fegaussianblur", "feimage", "femerge", "femergenode", "femorphology", "feoffset", "fepointlight",
    "fespecularlighting", "fespotlight", "fetile", "feturbulence", "foreignobject", "glyphref", "lineargradient",
    "radialgradient", "textpath",
];

/// The tree builder of a page, watched at each tag.
pub(crate) struct Builder {
    inner: TreeBuilder<Element, Tree>,
    is_of_old: bool,
    /// By `weight`, the elements made beside those written.
    extra: Cell<u64>,
    /// How many elements were in its lists when they were last looked at, and how many were made until then.
    kept: Cell<usize>,
    seen: Cell<usize>,
    /// How many marks of cells may stand in the list of formats for good: that of a cell goes with its end, but not when
    /// it ends with a `template` around it.
    marks: Cell<usize>,
    /// How many elements the builder may have looked at.
    looks: Cell<usize>,
    is_over: Cell<bool>,
}

impl Builder {
    /// `is_of_old`: as the browsers of older systems, on which the app runs too. They take no notice of most of what
    /// stands in a `select`, which those of today read as anywhere.
    pub(crate) fn new(is_of_old: bool) -> Self {
        let options = TreeBuilderOpts { scripting_enabled: false, ..TreeBuilderOpts::default() };
        Self {
            inner: TreeBuilder::new(Tree::default(), options),
            is_of_old,
            extra: Cell::new(0),
            kept: Cell::new(0),
            seen: Cell::new(0),
            marks: Cell::new(0),
            looks: Cell::new(0),
            is_over: Cell::new(false),
        }
    }

    /// Whether a `marker` of a drawing may be open: what comes next may lie in it.
    pub(crate) fn is_in_a_marker(&self) -> bool {
        let mut is_open = false;
        self.each_kept(|element| is_open |= element.name.expanded() == expanded_name!(svg "marker"));
        is_open
    }

    /// Whether the page is too deep, or a browser makes too much of it.
    pub(crate) fn is_over(&self) -> bool {
        self.is_over.get()
    }

    /// Builds on with the next token of the page that is written. When it is over, nothing more is made.
    pub(crate) fn read(&self, mut token: Token) -> TokenSinkResult<Element> {
        if self.is_over.get() {
            return TokenSinkResult::Continue;
        }
        let mut own = 0;
        if let Token::TagToken(tag) = &mut token {
            if self.is_of_old && !self.is_heard_of_old(tag) {
                return TokenSinkResult::Continue;
            }
            // It compares a format with each of those before it, which is dear.
            let is_format = tag.kind == TagKind::StartTag && FORMATS.contains(&&*tag.name);
            self.look(if is_format { 8 } else { 1 });
            if tag.kind == TagKind::StartTag {
                own = weight_of(&tag.attrs);
                if is_format {
                    tag.attrs = self.inner.sink.attributes_of_a_format(&tag.attrs);
                }
            } else if tag.name == local_name!("template") {
                self.marks.set(self.marks.get() + self.cells_in_the_template());
            }
        }
        let tree = &self.inner.sink;
        let before = tree.made.get();
        let Some(walls) = self.walls_for(&token) else { return TokenSinkResult::Continue };
        tree.walls.set(walls);
        *tree.ended.borrow_mut() = match &token {
            Token::TagToken(tag) if tag.kind == TagKind::EndTag => Some(tag.name.clone()),
            _ => None,
        };
        tree.begin();
        let go_on = self.inner.process_token(token, 1);
        tree.walls.set(Walls::None);
        self.extra.set(self.extra.get() + (tree.made.get() - before).saturating_sub(own));
        self.count_kept();
        self.is_over.set(
            self.extra.get() > PAGE_COPIES
                || tree.is_too_deep.get()
                || tree.is_out_of_order.get()
                || self.kept.get() > KEPT
                || tree.marquees.get() > RUNNING_TEXTS
                || self.looks.get() > LOOKS,
        );
        go_on
    }

    /// How many elements there are, and by `weight` those that nobody wrote and those copied.
    #[cfg(test)]
    pub(crate) fn figures(&self) -> (usize, u64, Option<u64>) {
        (self.inner.sink.count() - 1, self.extra.get(), self.inner.sink.copied())
    }

    /// The end of the page.
    pub(crate) fn finish(&self) -> Result<(), TooDeep> {
        let _ = self.read(Token::EOFToken);
        let is_over = self.is_over.get() || self.inner.sink.copied().is_none_or(|copied| copied > PAGE_COPIES);
        if is_over { Err(TooDeep) } else { Ok(()) }
    }

    /// The builder looks at what it keeps, `times` over, and once at the marks of cells, which end what a format is
    /// compared with.
    fn look(&self, times: usize) {
        let most = self.kept.get() + 2 * (self.inner.sink.count() - self.seen.get());
        self.looks.set(self.looks.get() + most * times + self.marks.get());
    }

    /// Goes through the open elements, the outermost first, and then through the formats.
    fn each_kept(&self, each: impl FnMut(&Element)) {
        self.look(1);
        self.inner.trace_handles(&Each(RefCell::new(each)));
    }

    /// An element adds at most one to each list, so they are counted only when they may be twice as long as they were.
    fn count_kept(&self) {
        let made = self.inner.sink.count();
        if 2 * (made - self.seen.get()) > self.kept.get().max(32) {
            let mut kept = 0;
            self.each_kept(|_| kept += 1);
            self.kept.set(kept);
            self.seen.set(made);
        }
    }

    /// What the builder is to take for a wall while it reads `token`: nothing where the rules of SVG and `MathML` ask for
    /// the names themselves. `None`: a browser takes no notice of `token`.
    fn walls_for(&self, token: &Token) -> Option<Walls> {
        let tag = match token {
            Token::CharacterTokens(_) => return Some(Walls::Html),
            Token::TagToken(tag) => tag,
            _ => return Some(Walls::None),
        };
        match tag.kind {
            TagKind::StartTag if matches!(&*tag.name, "mglyph" | "malignmark") => Some(Walls::None),
            TagKind::StartTag => Some(Walls::Html),
            // It ends the drawing, as the start of a paragraph does.
            TagKind::EndTag if tag.name == local_name!("p") => Some(Walls::Html),
            // In a drawing an end tag ends the last of its name when nothing of HTML is open in that.
            TagKind::EndTag if self.inner.adjusted_current_node_present_but_not_in_html_namespace() => {
                let last = self.inner.sink.asked.get();
                let (mut ends_a_part, mut is_in_svg, mut is_past) = (false, false, false);
                self.each_kept(|element| {
                    if element.node == last {
                        is_in_svg = element.name.ns == ns!(svg);
                    }
                    if !is_past && element.name.ns == ns!(html) {
                        ends_a_part = false;
                    } else if !is_past && element.name.local.eq_ignore_ascii_case(&tag.name) {
                        ends_a_part = true;
                    }
                    is_past |= element.node == last;
                });
                if ends_a_part {
                    Some(Walls::None)
                } else {
                    // The name is taken for that of SVG, which has a capital letter, and no element of HTML has it.
                    (!is_in_svg || !SVG_NAMES.contains(&&*tag.name)).then_some(Walls::All)
                }
            }
            TagKind::EndTag => Some(Walls::All),
        }
    }

    /// How many cells are open in the last open `template`.
    fn cells_in_the_template(&self) -> usize {
        let mut cells = None;
        self.each_kept(|element| match element.name.expanded() {
            expanded_name!(html "template") => cells = Some(0),
            name if *name.ns == ns!(html) && matches!(&**name.local, "td" | "th" | "caption") => {
                cells = cells.map(|cells| cells + 1);
            }
            _ => {}
        });
        cells.unwrap_or(0)
    }

    /// Whether an older browser takes notice of `tag`, which may end the `select` it stands in.
    fn is_heard_of_old(&self, tag: &Tag) -> bool {
        let (mut is_in_select, mut is_in_table, mut is_open) = (false, false, false);
        self.each_kept(|element| match element.name.expanded() {
            expanded_name!(html "template") => (is_in_select, is_in_table, is_open) = (false, false, false),
            expanded_name!(html "select") => is_in_select = true,
            name if *name.ns == ns!(html) && PARTS_OF_A_TABLE.contains(&&**name.local) => {
                is_in_table = true;
                is_open = (is_open && &**name.local != "table") || tag.name == *name.local;
            }
            _ => {}
        });
        if !is_in_select {
            return true;
        }
        let is_start = tag.kind == TagKind::StartTag;
        let ends_it = match &*tag.name {
            "option" | "optgroup" | "select" | "template" => return true,
            "hr" => return is_start,
            "input" | "keygen" | "textarea" => is_start,
            name if PARTS_OF_A_TABLE.contains(&name) => is_open || (is_start && is_in_table),
            _ => false,
        };
        if ends_it {
            let end = Tag { kind: TagKind::EndTag, name: local_name!("select"), attrs: Vec::new(), ..tag.clone() };
            let _ = self.inner.process_token(Token::TagToken(end), 1);
        }
        ends_it
    }
}

struct Each<F>(RefCell<F>);

impl<F: FnMut(&Element)> Tracer for Each<F> {
    type Handle = Element;

    fn trace_handle(&self, element: &Element) {
        (self.0.borrow_mut())(element);
    }
}
