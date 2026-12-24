//! The tokens of a page, each written again or left out.

use std::cell::RefCell;
use std::mem;
use std::path::Path;

use commander_core::{Address, read_address};
use html5ever::tendril::StrTendril;
use html5ever::tokenizer::states::RawKind::{self, Rawtext, Rcdata, ScriptData};
use html5ever::tokenizer::{Doctype, Tag, TagKind, Token, TokenSink, TokenSinkResult};
use html5ever::{Attribute, LocalName, QualName, local_name, ns};

use crate::attributes::{StyleSheet, Verdict, has_a_source, is_tag_name, judge, style_sheet, viewport};
use crate::css::{MARKERS, is_a_marker};
use crate::drawings::Drawings;
use crate::limits::Reading;
use crate::measure::Builder;
use crate::quirks::is_of_today;
use crate::{SafePage, TooDeep, style, write};

/// The most links of a page that get a number; one after them loses its `href`.
pub const PAGE_LINKS: usize = 10_000;

/// What becomes of an element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fate {
    Written,
    /// Written anew when it is a style sheet of the folder.
    Link,
    /// Written anew when it is the `viewport`.
    Meta,
    /// Its tags go, what it holds stays.
    Unwrapped,
    /// It goes with what it holds.
    Dropped,
    /// Likewise, and it is counted.
    Script,
    Frame,
    /// It is counted and holds nothing.
    EmptyFrame,
}

fn fate_of(name: &str) -> Fate {
    match name {
        "script" => Fate::Script,
        "iframe" | "object" | "applet" | "portal" | "fencedframe" => Fate::Frame,
        "frame" | "embed" => Fate::EmptyFrame,
        "frameset" | "noembed" | "noframes" => Fate::Dropped,
        "link" => Fate::Link,
        "meta" => Fate::Meta,
        "noscript" | "base" | "form" | "animate" | "animatemotion" | "animatetransform" | "set" | "discard" => {
            Fate::Unwrapped
        }
        // A browser copies the chosen `option` into the first at the end of each one, also of those in each other. The two
        // others do nothing today, and browsers and the standard differ in what one in a `template` leads to. The last
        // is an unknown name to a browser and a block to the parser's tree builder.
        "selectedcontent" | "basefont" | "bgsound" | "isindex" => Fate::Unwrapped,
        _ if is_tag_name(name) => Fate::Written,
        _ => Fate::Unwrapped,
    }
}

/// How a browser that runs no script reads what the element `name` holds, when that is no markup.
fn raw_kind(name: &str) -> Option<RawKind> {
    match name {
        "style" | "xmp" | "noembed" | "noframes" | "iframe" => Some(Rawtext),
        "script" => Some(ScriptData),
        "title" | "textarea" => Some(Rcdata),
        _ => None,
    }
}

/// How the tokenizer is to go on after the start tag `name`.
pub(crate) fn go_on_after(name: &str) -> TokenSinkResult<()> {
    match raw_kind(name) {
        Some(kind) => TokenSinkResult::RawData(kind),
        None if name == "plaintext" => TokenSinkResult::Plaintext,
        None => TokenSinkResult::Continue,
    }
}

/// The name an element is written with. Those whose content is raw have none of their own, nor has `search`, which each
/// browser puts at another place in the tree.
fn written_name(name: &LocalName) -> LocalName {
    match &**name {
        "xmp" | "listing" | "plaintext" => LocalName::from("pre"),
        "search" => local_name!("div"),
        _ => name.clone(),
    }
}

fn attribute(name: &str, value: &str) -> Attribute {
    Attribute { name: QualName::new(None, ns!(), name.into()), value: value.into() }
}

/// An element that is left out with what it holds.
struct Skipped {
    name: LocalName,
    /// How many more of its name are open in it.
    inner: usize,
}

struct Page<'a> {
    file: &'a Path,
    links_at: &'a str,
    safe: SafePage,
    /// Gets each token that is written.
    builder: Builder,
    drawings: Drawings,
    /// Whether anything but white space, comments and a document type was read.
    is_started: bool,
    skipped: Option<Skipped>,
    reading: Reading,
    /// The name of the `video` or `audio` that is open, until an address of it is found.
    player: Option<LocalName>,
    /// The text of the `style` that is open.
    style: Option<String>,
    /// Whether the last token but an error ended with the last `>` that was read.
    ended_a_token: bool,
}

pub(crate) struct Sink<'a>(RefCell<Page<'a>>);

impl<'a> Sink<'a> {
    pub(crate) fn new(file: &'a Path, links_at: &'a str, builder: Builder) -> Self {
        Self(RefCell::new(Page {
            file,
            links_at,
            safe: SafePage {
                html: String::new(),
                links: Vec::new(),
                scripts: 0,
                remote_images: 0,
                remote_styles: 0,
                frames: 0,
                media: 0,
            },
            builder,
            drawings: Drawings::default(),
            is_started: false,
            skipped: None,
            reading: Reading::Markup,
            player: None,
            style: None,
            ended_a_token: false,
        }))
    }

    pub(crate) fn reading(&self) -> Reading {
        self.0.borrow().reading.clone()
    }

    /// Whether the piece just read ended a token, so that the next one starts in a text.
    pub(crate) fn ended_a_token(&self) -> Result<bool, TooDeep> {
        let mut page = self.0.borrow_mut();
        if page.builder.is_over() { Err(TooDeep) } else { Ok(mem::take(&mut page.ended_a_token)) }
    }

    pub(crate) fn finish(self) -> Result<(SafePage, Builder), TooDeep> {
        let page = self.0.into_inner();
        page.builder.finish()?;
        Ok((page.safe, page.builder))
    }
}

impl TokenSink for Sink<'_> {
    type Handle = ();

    fn process_token(&self, token: Token, _line: u64) -> TokenSinkResult<()> {
        let mut page = self.0.borrow_mut();
        match token {
            Token::TagToken(tag) => {
                page.ended_a_token = true;
                page.start();
                match tag.kind {
                    TagKind::StartTag => {
                        page.start_tag(&tag);
                        return go_on_after(&tag.name);
                    }
                    TagKind::EndTag => page.end_tag(&tag.name),
                }
            }
            Token::CharacterTokens(text) => {
                // In a script what looks like its end tag may be text; no reference is read there, so a `>` is one.
                page.ended_a_token = text.ends_with('>') && page.is_in_a_script();
                page.text(&text);
            }
            Token::DoctypeToken(doctype) => {
                page.ended_a_token = true;
                page.doctype(&doctype);
            }
            Token::CommentToken(_) => page.ended_a_token = true,
            Token::EOFToken => page.end(),
            Token::NullCharacterToken | Token::ParseError(_) => {}
        }
        TokenSinkResult::Continue
    }
}

impl Page<'_> {
    fn is_in_a_script(&self) -> bool {
        matches!(&self.reading, Reading::Raw(name) if &**name == "script")
    }

    /// Called before anything of the page is written.
    fn start(&mut self) {
        if !self.is_started {
            self.is_started = true;
            self.write_start(local_name!("meta"), vec![attribute("charset", "utf-8")], false);
        }
    }

    fn write_start(&mut self, name: LocalName, attributes: Vec<Attribute>, ends_itself: bool) {
        write::start_tag(&mut self.safe.html, &name, &attributes, ends_itself);
        self.build(TagKind::StartTag, name, attributes, ends_itself);
    }

    fn write_end(&mut self, name: LocalName) {
        write::end_tag(&mut self.safe.html, &name);
        self.build(TagKind::EndTag, name, Vec::new(), false);
    }

    fn build(&self, kind: TagKind, name: LocalName, attrs: Vec<Attribute>, self_closing: bool) {
        let tag = Tag { kind, name, self_closing, attrs, had_duplicate_attributes: false };
        // How to read on was told by the tag of the page.
        let _ = self.builder.read(Token::TagToken(tag));
    }

    /// The first one decides how the page is laid out: as today, or as old browsers did when none is written.
    fn doctype(&mut self, doctype: &Doctype) {
        if !self.is_started {
            if is_of_today(doctype) {
                self.safe.html.push_str("<!DOCTYPE html>");
                let doctype = Doctype { name: Some("html".into()), ..Doctype::default() };
                let _ = self.builder.read(Token::DoctypeToken(doctype));
            }
            self.start();
        }
    }

    fn text(&mut self, text: &str) {
        if self.skipped.is_some() {
            return;
        }
        if let Some(style) = &mut self.style {
            style.push_str(text);
            return;
        }
        // White space before the page is no part of it, and a document type may follow.
        let text = if self.is_started { text } else { text.trim_start_matches([' ', '\t', '\n', '\r', '\u{c}']) };
        if !text.is_empty() {
            self.start();
            write::text(&mut self.safe.html, text);
            let _ = self.builder.read(Token::CharacterTokens(text.into()));
        }
    }

    fn start_tag(&mut self, tag: &Tag) {
        self.reading = match go_on_after(&tag.name) {
            TokenSinkResult::RawData(_) => Reading::Raw(tag.name.clone()),
            TokenSinkResult::Plaintext => Reading::Plain,
            _ => Reading::Markup,
        };
        let fate = fate_of(&tag.name);
        if let Some(skipped) = &mut self.skipped {
            skipped.inner += usize::from(skipped.name == tag.name);
            // Of a frameset nothing is said but its frames.
            let is_frame = matches!(fate, Fate::Frame | Fate::EmptyFrame);
            self.safe.frames += u32::from(is_frame && &*skipped.name == "frameset");
            return;
        }
        match fate {
            Fate::Script => self.safe.scripts += 1,
            Fate::Frame | Fate::EmptyFrame => self.safe.frames += 1,
            Fate::Dropped => {}
            Fate::Written => return self.element(tag),
            Fate::Link => self.style_sheet(tag),
            Fate::Meta => self.meta(tag),
            Fate::Unwrapped => self.count_scripts(tag),
        }
        if matches!(fate, Fate::Script | Fate::Frame | Fate::Dropped) {
            self.skipped = Some(Skipped { name: tag.name.clone(), inner: 0 });
        }
    }

    fn element(&mut self, tag: &Tag) {
        let name = written_name(&tag.name);
        self.count_media(tag);
        let mut attributes = self.attributes(tag);
        self.empty_markers(&tag.name, &mut attributes);
        // In a drawing it ends the element. What follows a raw one is its content to the tokenizer, whatever its slash
        // says.
        self.write_start(name.clone(), attributes, tag.self_closing && self.reading == Reading::Markup);
        if &*name == "style" {
            self.style = Some(String::new());
        }
    }

    /// Leaves no marker in a marker: a few lines of them that lie in each other would be drawn millions of times. A
    /// `marker` says itself that it has none, or what it holds would have those of the elements around it. What a style
    /// sheet sets stays.
    fn empty_markers(&self, name: &str, attributes: &mut Vec<Attribute>) {
        let sets_one = |each: &Attribute| is_a_marker(&each.name.local, &each.value);
        let is_marker = name == "marker";
        let may_bring_one = name == "use" || attributes.iter().any(sets_one);
        if !is_marker && (!may_bring_one || !self.builder.is_in_a_marker()) {
            return;
        }
        // What a `use` copies may have a marker.
        let is_copy = |each: &Attribute| name == "use" && matches!(&*each.name.local, "href" | "xlink:href");
        attributes.retain(|each| !sets_one(each) && !is_copy(each));
        if is_marker {
            attributes.retain(|each| !MARKERS.contains(&&*each.name.local));
            attributes.extend(MARKERS.iter().skip(1).map(|name| attribute(name, "none")));
        }
    }

    /// A film is counted once, whether its address is its own or that of a `source` in it.
    fn count_media(&mut self, tag: &Tag) {
        let is_player = matches!(&*tag.name, "video" | "audio");
        if is_player {
            self.player = Some(tag.name.clone());
        }
        if (is_player || &*tag.name == "source") && self.player.is_some() && has_a_source(&tag.attrs) {
            self.player = None;
            self.safe.media += 1;
        }
    }

    fn attributes(&mut self, tag: &Tag) -> Vec<Attribute> {
        let mut written = Vec::with_capacity(tag.attrs.len());
        let mut lost_a_picture = false;
        for each in &tag.attrs {
            let (name, value) = (&*each.name.local, &each.value);
            match judge(&tag.name, name, value) {
                Verdict::Kept if self.drawings.take(name, value) => written.push(each.clone()),
                Verdict::Kept | Verdict::Dropped => {}
                Verdict::Script => self.safe.scripts += 1,
                Verdict::RemotePicture => lost_a_picture = true,
                Verdict::Link => {
                    if let Some(value) = self.link(value) {
                        written.push(Attribute { name: each.name.clone(), value });
                    }
                }
            }
        }
        self.safe.remote_images += u32::from(lost_a_picture);
        written
    }

    /// What is written of the address of a link.
    fn link(&mut self, value: &StrTendril) -> Option<StrTendril> {
        match read_address(self.file, value) {
            Address::Here { .. } | Address::Inside { .. } => Some(value.clone()),
            Address::Web { address } if self.safe.links.len() < PAGE_LINKS => {
                let number = format!("{}{}", self.links_at, self.safe.links.len());
                self.safe.links.push(address);
                Some(number.into())
            }
            Address::Web { .. } | Address::Refused => None,
        }
    }

    fn style_sheet(&mut self, tag: &Tag) {
        self.count_scripts(tag);
        match style_sheet(&tag.attrs) {
            StyleSheet::No => {}
            StyleSheet::Remote => self.safe.remote_styles += 1,
            StyleSheet::Inside { href, media, title } => {
                let values = [("rel", Some("stylesheet")), ("href", Some(href)), ("media", media), ("title", title)];
                let written = values.into_iter().filter_map(|(name, value)| value.map(|value| attribute(name, value)));
                self.write_start(local_name!("link"), written.collect(), false);
            }
        }
    }

    fn meta(&mut self, tag: &Tag) {
        self.count_scripts(tag);
        if let Some(content) = viewport(&tag.attrs) {
            self.write_start(
                local_name!("meta"),
                vec![attribute("name", "viewport"), attribute("content", content)],
                false,
            );
        }
    }

    /// The scripts in the attributes of a tag that is not written, or written anew.
    fn count_scripts(&mut self, tag: &Tag) {
        let is_script = |each: &&Attribute| judge(&tag.name, &each.name.local, &each.value) == Verdict::Script;
        self.safe.scripts += u32::try_from(tag.attrs.iter().filter(is_script).count()).unwrap_or(u32::MAX);
    }

    fn end_tag(&mut self, name: &LocalName) {
        self.reading = Reading::Markup;
        if let Some(skipped) = &mut self.skipped {
            if skipped.name != *name {
                return;
            }
            match skipped.inner.checked_sub(1) {
                Some(inner) => skipped.inner = inner,
                None => self.skipped = None,
            }
            return;
        }
        // What follows the end of the page still belongs to it, and browsers and the standard differ in what a line end
        // there leads to.
        if fate_of(name) != Fate::Written || matches!(&**name, "html" | "body") {
            return;
        }
        self.end_style();
        if self.player.as_ref() == Some(name) {
            self.player = None;
        }
        if &**name == "br" {
            // As a browser reads it.
            self.write_start(local_name!("br"), Vec::new(), false);
        } else {
            self.write_end(written_name(name));
        }
    }

    fn end_style(&mut self) {
        if let Some(text) = self.style.take() {
            let mut text = style::without_markup(&text);
            if !self.drawings.take_style(&text) {
                text.clear();
            }
            self.safe.html.push_str(&text);
            let _ = self.builder.read(Token::CharacterTokens(text.into()));
        }
    }

    /// The end of the text. A raw element that is still open is closed: how it is read ends with it.
    fn end(&mut self) {
        self.start();
        self.end_style();
        let open = match mem::replace(&mut self.reading, Reading::Markup) {
            Reading::Markup => return,
            Reading::Raw(name) => name,
            Reading::Plain => LocalName::from("plaintext"),
        };
        if self.skipped.is_none() {
            self.write_end(written_name(&open));
        }
    }
}
