//! The shape of the tree that a page makes.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::hash::{BuildHasher, RandomState};
use std::rc::Rc;

use html5ever::interface::{AppendNode, AppendText, ElementFlags, NodeOrText, QuirksMode, TreeSink};
use html5ever::tendril::StrTendril;
use html5ever::{Attribute, LocalName, Namespace, QualName, expanded_name, local_name, ns};

use crate::copies::{Copies, named, plain, weight};
use crate::looks::{Looks, looks_of, stand_in};
use crate::measure::PAGE_DEPTH;

/// An element as the tree builder holds it, or the document.
pub(crate) type Element = Rc<Open>;

pub(crate) struct Open {
    /// Its number in the tree. The document has 0.
    pub(crate) node: u32,
    pub(crate) name: QualName,
    /// What the builder is told instead while it is to take these for walls.
    alias: Option<(Walls, QualName)>,
    /// Whether it is an element of `MathML` that holds HTML by its attribute.
    holds_html: bool,
}

/// The elements of SVG and `MathML` that no end tag of HTML passes, nor the next `li`, as the standard has it. The tree
/// builder does not know it of all of them, so it is told another name of theirs while it reads a tag as HTML. So it is
/// with a `thead`, which it forgets to be like a `tbody`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Walls {
    None,
    /// Those that hold HTML, and `thead`.
    Html,
    /// An `annotation-xml` too that holds none.
    All,
}

/// An element with its `nest`, which is what lies in it. The builder can move a whole nest to another element, so an
/// element knows the nest it lies in and not the element. The numbers are short, as a page may have millions.
struct Node {
    /// The nest it lies in, or `NOWHERE`.
    around: u32,
    nest: u32,
    depth: u32,
    /// How long its tag is.
    length: u32,
    /// Of the nest with this number: whose it is, and how long the text in it is.
    owner: u32,
    text: u32,
}

const NOWHERE: u32 = u32::MAX;

/// What the tree builder makes, without a name or a word of the page.
pub(crate) struct Tree {
    document: Element,
    /// The walls that the builder is told of, but for a `thead` that the end tag of this name is about.
    pub(crate) walls: Cell<Walls>,
    pub(crate) ended: RefCell<Option<LocalName>>,
    /// The last element whose name the builder asked for.
    pub(crate) asked: Cell<u32>,
    nodes: RefCell<Vec<Node>>,
    /// The elements with an `id`, in the order of their numbers, and the elements that `use` one, each with its hash.
    ids: RefCell<Vec<(u32, u64)>>,
    uses: RefCell<Vec<(u32, u64)>>,
    /// By `weight`, all elements.
    pub(crate) made: Cell<u64>,
    /// How many `marquee` there are, closed ones too.
    pub(crate) marquees: Cell<usize>,
    pub(crate) is_too_deep: Cell<bool>,
    /// How many elements there were before the tag that is read, and below how many blocks it moved a format.
    before: Cell<usize>,
    moves: Cell<usize>,
    /// Whether a tag moved a format below eight blocks, the most there may be, and past another format. The web view
    /// keeps the two in the other order than the standard, and from there on it may open hundreds where that opens none.
    pub(crate) is_out_of_order: Cell<bool>,
    hasher: RandomState,
}

impl Default for Tree {
    fn default() -> Self {
        let name = QualName::new(None, ns!(), local_name!(""));
        Self {
            document: Rc::new(Open { node: 0, name, alias: None, holds_html: false }),
            walls: Cell::new(Walls::None),
            ended: RefCell::default(),
            asked: Cell::new(0),
            nodes: RefCell::new(vec![Node::new(0, 0)]),
            ids: RefCell::default(),
            uses: RefCell::default(),
            made: Cell::new(0),
            marquees: Cell::new(0),
            is_too_deep: Cell::new(false),
            before: Cell::new(0),
            moves: Cell::new(0),
            is_out_of_order: Cell::new(false),
            hasher: RandomState::new(),
        }
    }
}

impl Node {
    fn new(node: u32, length: u32) -> Self {
        Self { around: NOWHERE, nest: node, depth: 0, length, owner: node, text: 0 }
    }
}

/// What is written of a page is far below 4 GB.
pub(crate) fn short(number: usize) -> u32 {
    u32::try_from(number).unwrap_or(NOWHERE)
}

pub(crate) fn long(number: u32) -> usize {
    usize::try_from(number).unwrap_or(usize::MAX)
}

fn length_of(attributes: &[Attribute]) -> u32 {
    short(attributes.iter().map(|each| each.name.local.len() + each.value.len() + " =\"\"".len()).sum())
}

/// What it costs a browser to make the element of a tag with these attributes.
pub(crate) fn weight_of(attributes: &[Attribute]) -> u64 {
    weight(1, length_of(attributes).into())
}

fn value_of<'a>(attributes: &'a [Attribute], space: &Namespace, name: &str) -> Option<&'a str> {
    attributes.iter().find(|each| each.name.ns == *space && &*each.name.local == name).map(|each| &*each.value)
}

impl Tree {
    /// How many elements there are.
    pub(crate) fn count(&self) -> usize {
        self.nodes.borrow().len()
    }

    /// A tag comes, or a text.
    pub(crate) fn begin(&self) {
        self.before.set(self.count());
        self.moves.set(0);
    }

    /// The element that `element` lies in.
    fn around(&self, element: &Element) -> Option<u32> {
        let nodes = self.nodes.borrow();
        let around = nodes.get(long(element.node))?.around;
        nodes.get(long(around)).map(|nest| nest.owner)
    }

    /// Two with one hash would be taken for one.
    fn hash_of(&self, name: &[u8]) -> u64 {
        self.hasher.hash_one(name)
    }

    /// What is kept of these attributes.
    fn looks(&self, attributes: &[Attribute]) -> Looks {
        let id = value_of(attributes, &ns!(), "id").map(|id| self.hash_of(&plain(id)));
        looks_of(attributes).unwrap_or_else(|| Looks { length: length_of(attributes), id })
    }

    /// What the builder gets in the place of the `attributes` of a format.
    pub(crate) fn attributes_of_a_format(&self, attributes: &[Attribute]) -> Vec<Attribute> {
        if attributes.is_empty() {
            return Vec::new();
        }
        // The names as words: the hash that a name brings along is short and its key is known.
        vec![stand_in(attributes, self.looks(attributes), |name, value| self.hasher.hash_one((name, value)))]
    }

    fn put(&self, around: u32, child: NodeOrText<Element>) {
        let mut nodes = self.nodes.borrow_mut();
        let Some((nest, depth)) = nodes.get(long(around)).map(|node| (node.nest, node.depth + 1)) else { return };
        match child {
            AppendText(text) => {
                if let Some(nest) = nodes.get_mut(long(nest)) {
                    nest.text = nest.text.saturating_add(short(text.len()));
                }
            }
            AppendNode(child) => {
                if let Some(node) = nodes.get_mut(long(child.node)) {
                    (node.around, node.depth) = (nest, depth);
                    // `html` and `body` are around everything.
                    self.is_too_deep.set(self.is_too_deep.get() || long(depth) > PAGE_DEPTH + 2);
                }
            }
        }
    }

    /// What all the `use` of the page make, by `weight`. `None`: some copy each other.
    pub(crate) fn copied(&self) -> Option<u64> {
        let (nodes, ids, uses) = (self.nodes.borrow(), self.ids.borrow(), self.uses.borrow());
        if uses.is_empty() {
            return Some(0);
        }
        let mut copies = Copies::of(uses.iter().map(|(_, id)| *id));
        let id_of =
            |node: usize| ids.binary_search_by_key(&node, |(node, _)| long(*node)).ok().and_then(|at| ids.get(at));
        // The part of the page that each element belongs to.
        let mut parts: Vec<Option<u32>> = vec![None; nodes.len()];
        let mut inner = Vec::new();
        for node in 0..nodes.len() {
            // Up to the first element whose part is known, and back.
            let mut outer = Some(node);
            let mut part = None;
            while let Some(node) = outer.filter(|_| part.is_none()) {
                part = parts.get(node).copied().flatten();
                if part.is_none() {
                    inner.push(node);
                }
                let nest = nodes.get(node).and_then(|node| nodes.get(long(node.around)));
                outer = nest.map(|nest| long(nest.owner));
            }
            let mut part = part.unwrap_or(0);
            while let Some(node) = inner.pop() {
                part = copies.part(part, id_of(node).map(|(_, id)| *id));
                if let Some(place) = parts.get_mut(node) {
                    *place = Some(part);
                }
            }
            if let Some(node) = nodes.get(node) {
                copies.add(part, node.length, nodes.get(long(node.nest)).map_or(0, |nest| nest.text));
            }
        }
        for (node, id) in uses.iter() {
            copies.copy(parts.get(long(*node)).copied().flatten().unwrap_or(0), *id);
        }
        copies.count()
    }
}

impl TreeSink for Tree {
    type Handle = Element;
    type Output = ();
    type ElemName<'a> = &'a QualName;

    fn finish(self) {}

    fn parse_error(&self, _message: Cow<'static, str>) {}

    fn get_document(&self) -> Element {
        Rc::clone(&self.document)
    }

    fn elem_name<'a>(&'a self, element: &'a Element) -> &'a QualName {
        self.asked.set(element.node);
        let ended = self.ended.borrow();
        let is_ended = |name: &QualName| element.name.ns == ns!(html) && ended.as_ref() == Some(&name.local);
        match &element.alias {
            Some((wall, alias)) if *wall <= self.walls.get() && !is_ended(&element.name) && !is_ended(alias) => alias,
            _ => &element.name,
        }
    }

    fn create_element(&self, name: QualName, attributes: Vec<Attribute>, flags: ElementFlags) -> Element {
        let Looks { length, id } = self.looks(&attributes);
        self.made.set(self.made.get() + weight(1, length.into()));
        let mut nodes = self.nodes.borrow_mut();
        let node = short(nodes.len());
        nodes.push(Node::new(node, length));
        if let Some(id) = id {
            self.ids.borrow_mut().push((node, id));
        }
        let href = || value_of(&attributes, &ns!(), "href").or_else(|| value_of(&attributes, &ns!(xlink), "href"));
        if name.expanded() == expanded_name!(svg "use")
            && let Some(id) = href().and_then(named)
        {
            self.uses.borrow_mut().push((node, self.hash_of(&id)));
        }
        if name.expanded() == expanded_name!(html "marquee") {
            self.marquees.set(self.marquees.get() + 1);
        }
        let holds_html = flags.mathml_annotation_xml_integration_point;
        // `applet` is such a wall in HTML. It is never written, so no tag of the page can mean it.
        let alias = match (&name.ns, &*name.local) {
            (&ns!(svg), "foreignObject" | "desc" | "title") | (&ns!(mathml), "mi" | "mo" | "mn" | "ms" | "mtext") => {
                Some((Walls::Html, local_name!("applet")))
            }
            (&ns!(mathml), "annotation-xml") => {
                Some((if holds_html { Walls::Html } else { Walls::All }, local_name!("applet")))
            }
            (&ns!(html), "thead") => Some((Walls::Html, local_name!("tbody"))),
            _ => None,
        };
        let alias = alias.map(|(wall, alias)| (wall, QualName::new(None, ns!(html), alias)));
        Rc::new(Open { node, name, alias, holds_html })
    }

    /// No comment and no instruction is written.
    fn create_comment(&self, _text: StrTendril) -> Element {
        Rc::clone(&self.document)
    }

    fn create_pi(&self, _target: StrTendril, _data: StrTendril) -> Element {
        Rc::clone(&self.document)
    }

    fn append(&self, parent: &Element, child: NodeOrText<Element>) {
        self.put(parent.node, child);
    }

    fn append_based_on_parent_node(&self, element: &Element, before: &Element, child: NodeOrText<Element>) {
        self.put(self.around(element).unwrap_or(before.node), child);
    }

    fn append_doctype_to_document(&self, _name: StrTendril, _public: StrTendril, _system: StrTendril) {}

    /// What a `template` holds counts as an element in it.
    fn get_template_contents(&self, element: &Element) -> Element {
        Rc::clone(element)
    }

    fn same_node(&self, one: &Element, other: &Element) -> bool {
        one.node == other.node
    }

    fn set_quirks_mode(&self, _mode: QuirksMode) {}

    /// `other` was just made and holds nothing, so the two nests change places. The builder asks for it once for each
    /// block that a format is moved below, and makes each format again that it passes.
    fn reparent_children(&self, element: &Element, other: &Element) {
        self.moves.set(self.moves.get() + 1);
        if self.moves.get() == 8 && self.count() - self.before.get() > 8 {
            self.is_out_of_order.set(true);
        }
        let mut nodes = self.nodes.borrow_mut();
        let nest_of = |nodes: &[Node], element: &Element| nodes.get(long(element.node)).map(|node| node.nest);
        let (Some(one), Some(another)) = (nest_of(&nodes, element), nest_of(&nodes, other)) else { return };
        for (element, nest) in [(element, another), (other, one)] {
            if let Some(node) = nodes.get_mut(long(element.node)) {
                node.nest = nest;
            }
            if let Some(nest) = nodes.get_mut(long(nest)) {
                nest.owner = element.node;
            }
        }
    }

    fn is_mathml_annotation_xml_integration_point(&self, element: &Element) -> bool {
        element.holds_html
    }

    fn append_before_sibling(&self, sibling: &Element, child: NodeOrText<Element>) {
        if let Some(around) = self.around(sibling) {
            self.put(around, child);
        }
    }

    fn add_attrs_if_missing(&self, _element: &Element, _attributes: Vec<Attribute>) {}

    fn remove_from_parent(&self, element: &Element) {
        if let Some(node) = self.nodes.borrow_mut().get_mut(long(element.node)) {
            node.around = NOWHERE;
        }
    }
}
