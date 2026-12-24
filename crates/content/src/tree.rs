//! A text of nested values as a tree whose branches fold.

use std::borrow::Cow;
use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use commander_core::{CancelToken, TreeKind};

use crate::encodings::TextEncoding;
use crate::line_ends::{LineBreak, line_breaks};
use crate::{json, xml};

#[cfg(test)]
mod tests;

/// How much of a text is read between two looks at the token.
pub(crate) const LOOK: usize = 1024 * 1024;

/// How many parts of a value of XML are joined between two looks at the token.
pub(crate) const PARTS_A_LOOK: usize = 64 * 1024;

/// The most nodes a tree has; a text of more is shown as text.
pub const TREE_NODES: u32 = 2_000_000;

/// The deepest nesting: a value inside 512 objects or arrays, an element inside 511 others.
pub const TREE_DEPTH: u16 = 512;

/// Why a text is no tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NoTree {
    /// It is not valid.
    #[error("it is not valid at line {line}")]
    Invalid {
        /// Where it stops being so, from 1.
        line: u64,
    },
    /// It is nested deeper than `TREE_DEPTH`.
    #[error("it is nested too deep")]
    TooDeep,
    /// It has more than `TREE_NODES`.
    #[error("it has too many values")]
    TooManyNodes,
    /// The reading was cancelled.
    #[error("it was cancelled")]
    Cancelled,
}

/// A text read whole: its nodes in the order of the text, each with places in it and never a copy, and which branches
/// are open. A clone shares the text and the nodes and folds by itself.
#[derive(Clone)]
pub struct Tree {
    content: Arc<Content>,
    /// Whether each node is open; never a node without children.
    open: Vec<bool>,
    /// The nodes that are not folded away, in the order of the text.
    shown: Vec<u32>,
}

struct Content {
    text: String,
    nodes: Vec<Node>,
    /// How many nodes are inside of none: the root, and in XML the comments beside it.
    tops: u32,
    format: Format,
}

/// What the text is, which says how a name and a value are written in it.
#[derive(Clone, Copy)]
enum Format {
    Json,
    Xml,
}

/// Prints how large it is, never a name or a value.
impl fmt::Debug for Tree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tree").field("nodes", &self.nodes()).field("shown", &self.shown()).finish_non_exhaustive()
    }
}

/// What is wrong is at the byte `at`: its line, counted with a look at the token once in `LOOK` bytes of line ends.
pub(crate) fn fault(text: &str, at: usize, cancel: &CancelToken) -> NoTree {
    let before = text.as_bytes().get(..at).unwrap_or(text.as_bytes());
    let mut after_return = None;
    let mut look_at = 0;
    let mut line = 1;
    for (at, line_break) in line_breaks(TextEncoding::UTF_8, before) {
        if at >= look_at {
            look_at = at + LOOK;
            if cancel.is_cancelled() {
                return NoTree::Cancelled;
            }
        }
        // The two of `\r\n` are one line end.
        line += u64::from(line_break == LineBreak::Return || after_return != Some(at));
        after_return = (line_break == LineBreak::Return).then_some(at + 1);
    }
    NoTree::Invalid { line }
}

/// One node as it is shown.
#[derive(Clone, PartialEq, Eq)]
pub struct TreeNode {
    /// How many nodes it is inside of.
    pub depth: u16,
    /// The one it is in; `None` for one inside of none.
    pub parent: Option<u32>,
    /// Its place among the children of that one, from 0.
    pub place: u32,
    /// How many children that one has; for one inside of none, how many are so.
    pub siblings: u32,
    /// The name of a member, of an element or of an attribute, the place of an item; `None` for any other.
    pub name: Option<String>,
    /// A text with its escapes or references read, a comment without its marks, anything else as it is written;
    /// empty for an object, an array and an element.
    pub value: String,
    /// What it is.
    pub kind: TreeKind,
    /// How many children it has.
    pub children: u32,
    /// Whether they are shown.
    pub open: bool,
}

/// Prints the lengths of the name and the value, never one of them.
impl fmt::Debug for TreeNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TreeNode")
            .field("depth", &self.depth)
            .field("name", &self.name.as_ref().map(String::len))
            .field("value", &self.value.len())
            .field("kind", &self.kind)
            .field("children", &self.children)
            .field("open", &self.open)
            .finish_non_exhaustive()
    }
}

/// A part of the text, which is far below 4 GB: `u32` keeps a node small.
#[derive(Clone, Copy)]
pub(crate) struct Span {
    from: u32,
    to: u32,
}

impl Span {
    pub(crate) fn new(from: usize, to: usize) -> Self {
        Self { from: small(from), to: small(to) }
    }

    fn range(self) -> Range<usize> {
        self.from as usize..self.to as usize
    }
}

fn small(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}

struct Node {
    /// One inside of none is its own.
    parent: u32,
    /// The number after that of its last descendant.
    end: u32,
    /// Its place among the children of its parent.
    place: u32,
    children: u32,
    /// Of a member, without its quotes; of an element or an attribute.
    name: Option<Span>,
    /// All of it.
    source: Span,
    depth: u16,
    kind: TreeKind,
}

/// The nodes of a text while it is read.
#[derive(Default)]
pub(crate) struct Growing {
    nodes: Vec<Node>,
    /// The branch under way.
    within: Option<u32>,
    tops: u32,
}

impl Growing {
    /// What the branch under way is; `None` outside of the root.
    pub(crate) fn within(&self) -> Option<TreeKind> {
        Some(self.nodes.get(self.within? as usize)?.kind)
    }

    /// Where the text of the branch under way begins.
    pub(crate) fn open_from(&self) -> Option<usize> {
        Some(self.nodes.get(self.within? as usize)?.source.from as usize)
    }

    /// Adds a value to the branch under way.
    pub(crate) fn leaf(&mut self, kind: TreeKind, name: Option<Span>, source: Span) -> Result<(), NoTree> {
        self.add(kind, name, source).map(drop)
    }

    /// Begins a branch at `from` in the one under way.
    pub(crate) fn begin(&mut self, kind: TreeKind, name: Option<Span>, from: usize) -> Result<(), NoTree> {
        if self.depth() >= TREE_DEPTH {
            return Err(NoTree::TooDeep);
        }
        self.within = Some(self.add(kind, name, Span::new(from, from))?);
        Ok(())
    }

    /// Ends the branch under way, whose text ends at `to`.
    pub(crate) fn end(&mut self, to: usize) {
        let end = small(self.nodes.len());
        let Some(branch) = self.within else { return };
        let Some(node) = self.nodes.get_mut(branch as usize) else { return };
        node.end = end;
        node.source.to = small(to);
        self.within = (node.parent != branch).then_some(node.parent);
    }

    /// How many branches the next node is inside of.
    fn depth(&self) -> u16 {
        self.within.and_then(|branch| self.nodes.get(branch as usize)).map_or(0, |branch| branch.depth + 1)
    }

    fn add(&mut self, kind: TreeKind, name: Option<Span>, source: Span) -> Result<u32, NoTree> {
        let node = small(self.nodes.len());
        if node >= TREE_NODES {
            return Err(NoTree::TooManyNodes);
        }
        let depth = self.depth();
        let count = match self.within.and_then(|branch| self.nodes.get_mut(branch as usize)) {
            Some(branch) => &mut branch.children,
            None => &mut self.tops,
        };
        let place = *count;
        *count += 1;
        let parent = self.within.unwrap_or(node);
        self.nodes.push(Node { parent, end: node + 1, place, children: 0, name, source, depth, kind });
        Ok(node)
    }
}

impl Tree {
    /// Reads `text` as JSON (RFC 8259): the order, the doubled names and the numbers stay as they are written. At first
    /// the root alone is open. Beside `text` it takes 45 bytes a node, and while it is read up to twice that.
    ///
    /// # Errors
    ///
    /// Why it is no tree. Too deep a nesting and too many nodes end the reading at once.
    pub fn json(text: String, cancel: &CancelToken) -> Result<Self, NoTree> {
        let nodes = json::read(&text, cancel)?;
        Ok(Self::of(text, nodes, Format::Json))
    }

    /// Reads `text` as XML, as `json` reads its own: an attribute is a node before the other children of its element,
    /// and text, CDATA and references next to each other are one node, none when they are white space alone. No entity
    /// of the document is expanded and nothing outside of the text is opened. At first the root element alone is open.
    ///
    /// # Errors
    ///
    /// Why it is no tree, as `json`.
    pub fn xml(text: String, cancel: &CancelToken) -> Result<Self, NoTree> {
        let nodes = xml::read(&text, cancel)?;
        Ok(Self::of(text, nodes, Format::Xml))
    }

    fn of(text: String, Growing { nodes, tops, .. }: Growing, format: Format) -> Self {
        let mut open = vec![false; nodes.len()];
        let mut top = 0;
        while let Some(node) = nodes.get(top) {
            if let Some(is_open) = open.get_mut(top) {
                *is_open = node.children > 0;
            }
            top = node.end as usize;
        }
        let content = Arc::new(Content { text, nodes, tops, format });
        let mut tree = Self { content, open, shown: Vec::new() };
        tree.show();
        tree
    }

    /// How many nodes there are; a node's number is its place in the text, from 0.
    #[must_use]
    pub fn nodes(&self) -> u32 {
        small(self.content.nodes.len())
    }

    /// How many nodes are not folded away.
    #[must_use]
    pub fn shown(&self) -> u32 {
        small(self.shown.len())
    }

    /// The node at the place `at` of those shown.
    #[must_use]
    pub fn node_at(&self, at: u32) -> Option<u32> {
        self.shown.get(at as usize).copied()
    }

    /// Its place among those shown; `None` while it is folded away.
    #[must_use]
    pub fn place_of(&self, node: u32) -> Option<u32> {
        self.shown.binary_search(&node).ok().map(small)
    }

    /// The place of the node, or of the folded branch it is in.
    #[must_use]
    pub fn nearest_place(&self, node: u32) -> u32 {
        // Of the nodes shown the last one before a hidden one is the branch that hides it.
        small(self.shown.partition_point(|shown| *shown <= node).saturating_sub(1))
    }

    /// The node, its name and its value read no further than `characters` each. The value of a text or a comment of XML
    /// is without the white space at its ends, with which it is indented; `texts` and `source` keep it.
    #[must_use]
    pub fn node(&self, node: u32, characters: usize) -> Option<TreeNode> {
        let Node { parent, place, children, depth, kind, .. } = *self.get(node)?;
        let parent = (parent != node).then_some(parent);
        let siblings = parent.and_then(|parent| self.get(parent)).map_or(self.content.tops, |parent| parent.children);
        let (name, value) = self.written(node)?;
        let is_indented =
            matches!(self.content.format, Format::Xml) && matches!(kind, TreeKind::Text | TreeKind::Comment);
        let value = if is_indented { value.trimmed(characters) } else { value.first(characters) };
        Some(TreeNode {
            depth,
            parent,
            place,
            siblings,
            name: name.map(|name| name.first(characters)),
            value,
            kind,
            children,
            open: self.is_open(node) == Some(true),
        })
    }

    /// The whole name and the whole value of the node, as `node` gives them; no name is empty. A value that has to
    /// be joined of its parts ends where it is once `cancel` says so.
    #[must_use]
    pub fn texts(&self, node: u32, cancel: &CancelToken) -> [Cow<'_, str>; 2] {
        let Some((name, value)) = self.written(node) else { return Default::default() };
        [name.map(|name| name.whole(cancel)).unwrap_or_default(), value.whole(cancel)]
    }

    /// Whether its children are shown; `None` when there is no such node or it has none.
    #[must_use]
    pub fn is_open(&self, node: u32) -> Option<bool> {
        self.get(node).filter(|node| node.children > 0)?;
        self.open.get(node as usize).copied()
    }

    /// Opens or folds the node; what is folded inside of it stays so. `false` when there is no such node or it has no
    /// children.
    pub fn fold(&mut self, node: u32, open: bool) -> bool {
        let Some(before) = self.is_open(node) else { return false };
        if before != open {
            self.set(node, open);
            self.show();
        }
        true
    }

    /// Opens every node above it.
    pub fn reveal(&mut self, node: u32) {
        let mut below = node;
        while let Some(parent) = self.get(below).map(|node| node.parent).filter(|parent| *parent != below) {
            self.set(parent, true);
            below = parent;
        }
        if self.place_of(node).is_none() {
            self.show();
        }
    }

    /// The value of the node as the file has it, with all that is in it.
    #[must_use]
    pub fn source(&self, node: u32) -> Option<&str> {
        self.content.text.get(self.get(node)?.source.range())
    }

    fn get(&self, node: u32) -> Option<&Node> {
        self.content.nodes.get(node as usize)
    }

    fn set(&mut self, node: u32, open: bool) {
        if let Some(is_open) = self.open.get_mut(node as usize) {
            *is_open = open;
        }
    }

    /// Lists the nodes shown anew: over each folded one to the node after its last descendant.
    fn show(&mut self) {
        self.shown.clear();
        let mut node = 0;
        while let Some(Node { end, .. }) = self.content.nodes.get(node as usize) {
            self.shown.push(node);
            node = if self.open.get(node as usize) == Some(&true) { node + 1 } else { *end };
        }
    }

    fn written(&self, node: u32) -> Option<(Option<Written<'_>>, Written<'_>)> {
        let Node { parent, place, name, kind, .. } = self.get(node)?;
        let format = self.content.format;
        let name = match (name, format) {
            (Some(name), Format::Json) => Some(Written::Escaped(self.content.text.get(name.range())?)),
            (Some(name), Format::Xml) => Some(Written::Plain(self.content.text.get(name.range())?)),
            (None, Format::Json) if *parent != node => Some(Written::Place(*place)),
            (None, _) => None,
        };
        let source = self.source(node)?;
        let value = match (kind, format) {
            (TreeKind::Object | TreeKind::Array | TreeKind::Element, _) => Written::Plain(""),
            (TreeKind::Text, Format::Json) => Written::Escaped(json::unquoted(source)),
            (TreeKind::Text, Format::Xml) => Written::Joined(source, true),
            (TreeKind::Attribute, _) => {
                let name = self.get(node)?.name?.range().len();
                Written::Joined(xml::quoted(source, name), false)
            }
            (TreeKind::Comment, _) => Written::Plain(xml::commented(source)),
            (TreeKind::Number | TreeKind::Flag | TreeKind::Null, _) => Written::Plain(source),
        };
        Some((name, value))
    }
}

/// A name or a value as the text has it.
enum Written<'a> {
    Plain(&'a str),
    /// With escapes to be read.
    Escaped(&'a str),
    /// Of XML, with references and, where the flag says so, CDATA sections to be read.
    Joined(&'a str, bool),
    /// Of an item, which has no name but its place.
    Place(u32),
}

impl<'a> Written<'a> {
    fn whole(self, cancel: &CancelToken) -> Cow<'a, str> {
        match self {
            Self::Plain(text) => Cow::Borrowed(text),
            Self::Escaped(text) if !json::has_escapes(text) => Cow::Borrowed(text),
            Self::Escaped(text) => Cow::Owned(json::unescaped(text).collect()),
            Self::Joined(text, has_sections) if xml::is_plain(text, has_sections) => Cow::Borrowed(text),
            Self::Joined(text, has_sections) => {
                // No longer than what is written.
                let mut whole = String::with_capacity(text.len());
                for (at, (character, part)) in xml::parts(text, has_sections).enumerate() {
                    if at % PARTS_A_LOOK == 0 && cancel.is_cancelled() {
                        break;
                    }
                    whole.extend(character);
                    whole.push_str(part);
                }
                Cow::Owned(whole)
            }
            Self::Place(place) => Cow::Owned(place.to_string()),
        }
    }

    /// As `first`, of what is left without the white space at both ends; only of what XML writes.
    fn trimmed(self, characters: usize) -> String {
        match self {
            Self::Joined(text, has_sections) => trimmed(joined(text, has_sections), characters),
            Self::Plain(text) | Self::Escaped(text) => trimmed(text.chars(), characters),
            Self::Place(place) => place.to_string(),
        }
    }

    fn first(self, characters: usize) -> String {
        match self {
            Self::Plain(text) => text.chars().take(characters).collect(),
            Self::Escaped(text) => json::unescaped(text).take(characters).collect(),
            Self::Joined(text, has_sections) => joined(text, has_sections).take(characters).collect(),
            Self::Place(place) => place.to_string(),
        }
    }
}

/// The characters of a value of XML, its references and sections read.
fn joined(written: &str, has_sections: bool) -> impl Iterator<Item = char> + '_ {
    xml::parts(written, has_sections).flat_map(|(character, part)| character.into_iter().chain(part.chars()))
}

/// The first `characters` of `value` without the white space at both ends of the whole of it: what is at the end of a
/// cut stays, as more follows.
fn trimmed(value: impl Iterator<Item = char>, characters: usize) -> String {
    let is_space = |character: char| u8::try_from(character).is_ok_and(xml::is_space);
    let mut value = value.skip_while(|character| is_space(*character));
    let mut first: String = value.by_ref().take(characters).collect();
    if value.all(is_space) {
        first.truncate(first.trim_end_matches(is_space).len());
    }
    first
}
