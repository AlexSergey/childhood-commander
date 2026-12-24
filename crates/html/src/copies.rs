//! What the `use` elements of a page copy.
//!
//! A browser draws a `use` as a copy of the element it names, with the copies in it. A few lines that name each other
//! make millions of elements, so the copies are counted, once, when the whole page is read.

use std::collections::HashMap;

use crate::tree::{long, short};

/// The page itself, or an element that a `use` names; or an `id`, which more than one element may have.
#[derive(Default)]
struct Node {
    is_id: bool,
    /// The element around it.
    around: Option<u32>,
    /// How many elements it is, with those in it, and how long they are written.
    elements: u64,
    length: u64,
    /// The first of its `edges`.
    edge: Option<u32>,
}

/// From an element to one in it or to the `id` that a `use` in it names; from an `id` to its elements.
struct Edge {
    to: u32,
    next: Option<u32>,
}

/// How far a node is counted.
#[derive(Clone, Copy)]
enum Copied {
    No,
    Counting,
    Yes(u64),
}

pub(crate) struct Copies {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    /// The nodes of the `id`s, each by its hash.
    ids: HashMap<u64, u32>,
}

/// How much dearer a byte of a text is than one of a tag: a browser lays the text of each copy out letter by letter.
const TEXT: u64 = 20;

impl Node {
    fn weight(&self) -> u64 {
        weight(self.elements, self.length)
    }
}

/// What it costs a browser to make elements: a long one costs more than an element.
pub(crate) fn weight(elements: u64, length: u64) -> u64 {
    elements + length / 1_000
}

impl Copies {
    /// The page, with the `ids` that its `use` elements name.
    pub(crate) fn of(ids: impl Iterator<Item = u64>) -> Self {
        let mut copies = Self { nodes: vec![Node::default()], edges: Vec::new(), ids: HashMap::new() };
        for id in ids {
            let next = short(copies.nodes.len());
            if *copies.ids.entry(id).or_insert(next) == next {
                copies.nodes.push(Node { is_id: true, ..Node::default() });
            }
        }
        copies
    }

    /// The part of the page that an element in the part `around` belongs to: its own when a `use` names its `id`. The
    /// page itself is 0.
    pub(crate) fn part(&mut self, around: u32, id: Option<u64>) -> u32 {
        let Some(id) = id.and_then(|id| self.ids.get(&id).copied()) else { return around };
        let part = short(self.nodes.len());
        self.nodes.push(Node { around: Some(around), ..Node::default() });
        self.connect(around, part);
        self.connect(id, part);
        part
    }

    /// An element of `part`, with the lengths of its tag and of the text right in it.
    pub(crate) fn add(&mut self, part: u32, tag: u32, text: u32) {
        if let Some(node) = self.nodes.get_mut(long(part)) {
            node.elements += 1;
            node.length += u64::from(tag) + u64::from(text) * TEXT;
        }
    }

    /// A `use` of `id` in `part`; called when every element has its part.
    pub(crate) fn copy(&mut self, part: u32, id: u64) {
        let Some(id) = self.ids.get(&id).copied() else { return };
        let first = self.nodes.get(long(id)).and_then(|id| id.edge).and_then(|edge| self.edges.get(long(edge)));
        // A browser does not draw one that names the element it stands in.
        let is_itself = first.is_some_and(|edge| edge.to == part && edge.next.is_none());
        if !is_itself {
            self.connect(part, id);
        }
    }

    fn connect(&mut self, from: u32, to: u32) {
        let edge = short(self.edges.len());
        if let Some(node) = self.nodes.get_mut(long(from)) {
            self.edges.push(Edge { to, next: node.edge.replace(edge) });
        }
    }

    /// What all the `use` of the page make, by `weight`. `None`: some elements copy each other. A browser cuts such a
    /// circle at another place for each `use`, so what they make has no one number.
    pub(crate) fn count(mut self) -> Option<u64> {
        // An element stands after the one around it.
        for place in (0..self.nodes.len()).rev() {
            let Some(&Node { around: Some(around), elements, length, .. }) = self.nodes.get(place) else { continue };
            if let Some(node) = self.nodes.get_mut(long(around)) {
                node.elements += elements;
                node.length += length;
            }
        }
        let mut copied = vec![Copied::No; self.nodes.len()];
        // Each with its next edge and what was counted before it.
        let mut open = vec![(0, self.nodes.first()?.edge, 0)];
        while let Some((place, edge, sum)) = open.last_mut() {
            let Some(next) = edge.and_then(|edge| self.edges.get(long(edge))) else {
                *copied.get_mut(long(*place))? = Copied::Yes(*sum);
                open.pop();
                continue;
            };
            let (node, to, state) =
                (self.nodes.get(long(*place))?, self.nodes.get(long(next.to))?, copied.get_mut(long(next.to))?);
            match *state {
                Copied::No => {
                    *state = Copied::Counting;
                    open.push((next.to, to.edge, 0));
                    continue;
                }
                Copied::Counting => return None,
                // Of the elements with one `id` a browser takes the first, and the largest is counted.
                Copied::Yes(count) if node.is_id => *sum = (*sum).max(count.saturating_add(to.weight())),
                Copied::Yes(count) => *sum = sum.saturating_add(count),
            }
            *edge = next.next;
        }
        match copied.first() {
            Some(Copied::Yes(count)) => Some(*count),
            _ => None,
        }
    }
}

/// The name that the `address` of a `use` looks for, to be compared with `plain` of an `id`. `None`: it names nothing, or
/// its escapes are no UTF-8 once decoded. One browser reads those with U+FFFD and another as Latin-1, so such an address
/// is not written, and what is written is what is counted.
pub(crate) fn named(address: &str) -> Option<Vec<u8>> {
    let (_, name) = address.split_once('#')?;
    str::from_utf8(&decoded(name)).ok().map(plain)
}

/// The bytes of a part of an address, its escapes decoded once.
pub(crate) fn decoded(text: &str) -> Vec<u8> {
    let mut once = Vec::with_capacity(text.len());
    let mut left = text.as_bytes();
    while let [first, rest @ ..] = left {
        let escaped = escaped(left);
        once.push(escaped.unwrap_or(*first));
        left = if escaped.is_some() { rest.get(2..).unwrap_or_default() } else { rest };
    }
    once
}

/// `text` with its escapes decoded until none is left, and then without the white space around it: some browsers look for
/// an `id` as it is written and some decode it once, and here both find it. The space that ends an `id` is an escape in
/// the address, so it goes last. An address with a control character is never written.
pub(crate) fn plain(text: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(text.len());
    for byte in text.bytes() {
        bytes.push(byte);
        while let Some(start) = bytes.len().checked_sub(3)
            && let Some(byte) = bytes.get(start..).and_then(escaped)
        {
            bytes.truncate(start);
            bytes.push(byte);
        }
    }
    bytes.trim_ascii().to_vec()
}

/// The byte whose escape `bytes` begin with.
fn escaped(bytes: &[u8]) -> Option<u8> {
    let digit = |byte: u8| char::from(byte).to_digit(16).and_then(|digit| u8::try_from(digit).ok());
    let [b'%', high, low, ..] = bytes else { return None };
    digit(*high).zip(digit(*low)).map(|(high, low)| high * 16 + low)
}
