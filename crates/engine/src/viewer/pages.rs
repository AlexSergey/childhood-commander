//! A Markdown file as a document and an HTML file as its page: read below its folder and parsed by the session's
//! worker, with neither the lock nor a reader held while it is parsed. Nothing stops the parser: what it gives once its
//! work was cancelled is dropped.

use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_content::TextEncoding;
use commander_core::{
    Address, Block, ByteSize, CancelToken, ContentError, CoreKey, Document, Inline, Text, TextArg, VIEWER_NOTE_CUT,
    VIEWER_NOTE_FRAMES, VIEWER_NOTE_GROWN, VIEWER_NOTE_MEDIA, VIEWER_NOTE_REMOTE_IMAGES, VIEWER_NOTE_REMOTE_STYLES,
    VIEWER_NOTE_SCRIPTS, VIEWER_NOTE_TOO_DEEP, ViewerBody, ViewerMode, composed, core_text, read_address,
};
use commander_html::{SafePage, TooDeep, make_safe};
use commander_markdown::{MARKDOWN_LIMIT, Read, read_markdown};

use super::channel::{Channel, ShownPage, Token, address_of, links_at};
use super::reader::{NotWhole, ShownBytes, whole_text};
use super::rows::{NotShown, fall_back, too_large};
use super::session::{Session, Start};
use super::worker::{Taken, Unread, answer, change, note};
use crate::engine::Inner;

/// The largest HTML file shown as a page.
pub(crate) const PAGE_LIMIT: u64 = 16 * 1024 * 1024;

/// What a session knows of its file as a document or as a page.
#[derive(Clone, Debug, Default)]
pub(super) struct Paged {
    /// `None` until it is read.
    kept: Option<Kept>,
    /// What its addresses are counted from, kept with it.
    base: Base,
}

#[derive(Clone, Debug)]
enum Kept {
    Document(Arc<DocumentRead>),
    /// The channel has it.
    Page,
}

/// The folder of a document or a page, resolved on a disk, and the file below it.
#[derive(Clone, Debug, Default)]
struct Base {
    root: PathBuf,
    page: PathBuf,
}

/// A document whose addresses were read.
pub(crate) struct DocumentRead {
    /// Shared with each view of it.
    pub(crate) document: Arc<Document>,
    /// The address of each link as it is written, by its number. It never leaves the engine.
    pub(crate) links: Vec<String>,
    /// How many images are on the web, each counted in every place it stands in.
    pub(crate) remote_images: u32,
}

/// Prints how large it is, never an address or a word.
impl fmt::Debug for DocumentRead {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DocumentRead")
            .field("document", &self.document)
            .field("links", &self.links.len())
            .field("remote_images", &self.remote_images)
            .finish()
    }
}

impl Paged {
    /// Lets the document or the page go; whether there was one.
    pub(super) fn forget(&mut self) -> bool {
        self.kept.take().is_some()
    }

    pub(super) fn is_kept(&self) -> bool {
        self.kept.is_some()
    }

    /// Whether a page is kept, which the channel gives.
    pub(super) fn is_page(&self) -> bool {
        matches!(self.kept, Some(Kept::Page))
    }

    fn document(&self) -> Option<&Arc<DocumentRead>> {
        match self.kept.as_ref()? {
            Kept::Document(read) => Some(read),
            Kept::Page => None,
        }
    }

    /// The document as it is shown, once it is read.
    pub(super) fn body(&self, read: u32) -> Option<ViewerBody> {
        self.document().map(|kept| ViewerBody::Markdown { document: Arc::clone(&kept.document), read })
    }

    /// What the link `number` leads to, once the document is read.
    pub(super) fn link(&self, number: u32) -> Option<Address> {
        let link = self.document()?.links.get(usize::try_from(number).ok()?)?;
        Some(read_address(&self.base.page, link))
    }

    /// The folder its links lead into, once it is read.
    pub(super) fn root(&self) -> Option<&Path> {
        self.kept.as_ref().map(|_| self.base.root.as_path())
    }
}

/// The document of `text`, its images and its links into itself read; `page` is the file, relative to the root of the
/// session. Without a `token` nothing is given out, and no image has an address.
pub(crate) fn document(text: &str, page: &Path, token: Option<&Token>) -> DocumentRead {
    let Read { mut document, links, images } = read_markdown(text);
    // In the form the anchors of the headings are in.
    let here = links.iter().map(|link| match read_address(page, link) {
        Address::Here { fragment } => Some(composed(&fragment).into_owned()),
        Address::Inside { .. } | Address::Web { .. } | Address::Refused => None,
    });
    let images = images.iter().map(|image| match read_address(page, image) {
        Address::Inside { path, .. } => Picture::Inside(token.and_then(|token| address_of(token, &path))),
        Address::Web { .. } => Picture::Web,
        Address::Here { .. } | Address::Refused => Picture::Refused,
    });
    let mut addresses = Addresses { here: here.collect(), images: images.collect(), remote: 0 };
    addresses.write_blocks(&mut document.blocks);
    DocumentRead { document: Arc::new(document), links, remote_images: addresses.remote }
}

/// Where an image is, by its address.
enum Picture {
    /// In the folder, by its address of the channel.
    Inside(Option<String>),
    Web,
    Refused,
}

/// What each number of a link and of an image stands for, written into a document. It goes no deeper than the parser
/// did, which is `MARKDOWN_DEPTH`.
struct Addresses {
    here: Vec<Option<String>>,
    images: Vec<Picture>,
    remote: u32,
}

impl Addresses {
    fn write_blocks(&mut self, blocks: &mut [Block]) {
        for block in blocks {
            match block {
                Block::Heading { inlines, .. } | Block::Paragraph { inlines } => self.write(inlines),
                Block::Quote { blocks } | Block::Footnote { blocks, .. } => self.write_blocks(blocks),
                Block::List { items, .. } => items.iter_mut().for_each(|item| self.write_blocks(&mut item.blocks)),
                Block::Table { head, rows, .. } => {
                    head.iter_mut().chain(rows.iter_mut().flatten()).for_each(|cell| self.write(cell));
                }
                Block::Details { summary, blocks } => {
                    self.write(summary);
                    self.write_blocks(blocks);
                }
                Block::Code { .. } | Block::Rule => {}
            }
        }
    }

    fn write(&mut self, inlines: &mut [Inline]) {
        for inline in inlines {
            match inline {
                Inline::Image { address, .. } => *address = self.address_of(address.as_deref()),
                Inline::Link { link, here, inlines } => {
                    *here = usize::try_from(*link).ok().and_then(|link| self.here.get(link)?.clone());
                    self.write(inlines);
                }
                Inline::Styled { inlines, .. } => self.write(inlines),
                Inline::Text { .. } | Inline::Code { .. } | Inline::Break | Inline::FootnoteRef { .. } => {}
            }
        }
    }

    /// The address of the image whose number the parser left in the place of one.
    fn address_of(&mut self, number: Option<&str>) -> Option<String> {
        match self.images.get(number?.parse::<usize>().ok()?)? {
            Picture::Inside(address) => address.clone(),
            Picture::Web => {
                self.remote = self.remote.saturating_add(1);
                None
            }
            Picture::Refused => None,
        }
    }
}

/// Where a text is and what its addresses are made with.
struct Place<'a> {
    /// The file, relative to the root.
    page: &'a Path,
    /// Of the channel that will be: a new one for each read.
    token: &'a Token,
    /// Whether that channel gives files of the root: not for a phone's.
    has_folder: bool,
}

/// What was made of a text.
enum Made {
    Document(DocumentRead),
    Page(SafePage),
}

/// The text of a file as `mode` shows it.
fn make(mode: ViewerMode, text: &str, place: &Place<'_>) -> Result<Made, NotShown> {
    if mode == ViewerMode::Html {
        let safe = make_safe(text, place.page, &links_at(place.token));
        return safe.map(Made::Page).map_err(|TooDeep| NotShown::NotOne(core_text(VIEWER_NOTE_TOO_DEEP)));
    }
    Ok(Made::Document(document(text, place.page, place.has_folder.then_some(place.token))))
}

/// Reads the document or the page and shows it, if the session waits for it. A file above its limit is shown as text,
/// and so is a page that is too deep. Another mode, another encoding and the end of the work end it, and nothing of it
/// is told then.
pub(super) fn show(inner: &Arc<Inner>, start: &Start, taken: &Taken, bytes: &ShownBytes) -> Result<(), Box<Unread>> {
    show_by((inner, start, taken), bytes, make)
}

/// `show` with the parser given.
fn show_by(
    (inner, start, taken): (&Arc<Inner>, &Start, &Taken),
    bytes: &ShownBytes,
    parse: impl Fn(ViewerMode, &str, &Place<'_>) -> Result<Made, NotShown>,
) -> Result<(), Box<Unread>> {
    let mut begun = None;
    drop(change(inner, start, &taken.for_mode(None), |session| {
        if let Some(text) = session.file.reads_as().filter(|_| session.awaits_page()) {
            begun = Some((session.view.mode, session.new_turn(), text.encoding()));
        }
    }));
    let Some((mode, turn, encoding)) = begun else { return Ok(()) };
    let taken = taken.for_turn(mode, turn.clone());
    let bytes = bytes.until(&turn);
    let parse = |text: &str, place: &Place<'_>| parse(mode, text, place);
    let limit = if mode == ViewerMode::Html { PAGE_LIMIT } else { MARKDOWN_LIMIT };
    // A panic of the disk's adapter or of the parser is a failed read.
    let read =
        catch_unwind(AssertUnwindSafe(|| read_page(&bytes, encoding, taken.file.below(), (limit, &turn), parse)))
            .unwrap_or(Err(NotShown::Failed(ContentError::Failed)));
    match read {
        Ok(page) => {
            answer(inner, start, &taken, |session| {
                tell(session, page);
                if bytes.has_grown() {
                    note(session, core_text(VIEWER_NOTE_GROWN));
                }
            });
            Ok(())
        }
        Err(NotShown::Left) => Ok(()),
        Err(NotShown::NotOne(why)) => {
            answer(inner, start, &taken, |session| fall_back(session, mode, why));
            Ok(())
        }
        Err(NotShown::Failed(error)) => Err(Unread::boxed(taken, error)),
    }
}

/// What was read, and the channel it has its addresses by.
struct Page {
    read: PageRead,
    base: Base,
    channel: Option<Channel>,
}

enum PageRead {
    Document(DocumentRead),
    /// What was left out of the page, which the channel has.
    Page(Vec<(CoreKey, u32)>),
}

/// `below` is the folder of the file, or the root a link was followed in, and the file below it.
fn read_page(
    bytes: &ShownBytes,
    encoding: TextEncoding,
    below: Option<(&Path, &Path)>,
    (limit, turn): (u64, &CancelToken),
    parse: impl Fn(&str, &Place<'_>) -> Result<Made, NotShown>,
) -> Result<Page, NotShown> {
    let above = || NotShown::NotOne(too_large(TextArg::Size(ByteSize::new(limit))));
    let (root, page) = below.ok_or(NotShown::Failed(ContentError::NotAFile))?;
    let (resolved, file) = bytes.whole_below(root, page, limit).map_err(|error| match error {
        ContentError::TooLarge => above(),
        error => NotShown::Failed(error),
    })?;
    let text = whole_text(&*file, encoding, limit, turn).map_err(|error| match error {
        NotWhole::TooLarge => above(),
        NotWhole::Cancelled => NotShown::Left,
        NotWhole::Content(error) => NotShown::Failed(error),
    })?;
    drop(file);
    // A new token for each read: what the one before had an address for is not given out by it.
    let token = Token::new();
    let base = Base { root: resolved.clone().unwrap_or_else(|| root.to_path_buf()), page: page.to_path_buf() };
    let made = parse(&text, &Place { page, token: &token, has_folder: resolved.is_some() })?;
    match made {
        Made::Document(read) => {
            let channel = resolved.map(|root| Channel::to_pictures_of(root, token));
            Ok(Page { read: PageRead::Document(read), base, channel })
        }
        Made::Page(safe) => {
            let left_out = left_out(&safe);
            let page = ShownPage { html: safe.html, page: base.page.clone(), root: resolved, links: safe.links };
            // Only a page that has an address is offered as one.
            let channel = Channel::to_page(page, token).ok_or(NotShown::Failed(ContentError::Failed))?;
            Ok(Page { read: PageRead::Page(left_out), base, channel: Some(channel) })
        }
    }
}

/// What a page is shown without, in the order it is said, and how many of each.
fn left_out(page: &SafePage) -> Vec<(CoreKey, u32)> {
    vec![
        (VIEWER_NOTE_SCRIPTS, page.scripts),
        (VIEWER_NOTE_FRAMES, page.frames),
        (VIEWER_NOTE_REMOTE_IMAGES, page.remote_images),
        (VIEWER_NOTE_MEDIA, page.media),
        (VIEWER_NOTE_REMOTE_STYLES, page.remote_styles),
    ]
}

/// Keeps what was read and what it has its addresses by, and shows it with its notes.
fn tell(session: &mut Session, Page { read, base, channel }: Page) {
    let notes = &mut session.file.body_notes;
    let kept = match read {
        PageRead::Document(read) => {
            if read.document.cut {
                notes.push((ViewerMode::Markdown, core_text(VIEWER_NOTE_CUT)));
            }
            if read.remote_images > 0 {
                notes.push((ViewerMode::Markdown, counted(VIEWER_NOTE_REMOTE_IMAGES, read.remote_images)));
            }
            Kept::Document(Arc::new(read))
        }
        PageRead::Page(left_out) => {
            for (key, count) in left_out.into_iter().filter(|(_, count)| *count > 0) {
                // How many scripts there are says nothing to a reader.
                let note = if key == VIEWER_NOTE_SCRIPTS { core_text(key) } else { counted(key, count) };
                notes.push((ViewerMode::Html, note));
            }
            Kept::Page
        }
    };
    session.file.paged = Paged { kept: Some(kept), base };
    session.give_for_page(channel);
    if let Some(body) = session.at_hand() {
        session.view.body = body;
    }
}

fn counted(key: CoreKey, count: u32) -> Text {
    core_text(key).with("count", TextArg::Count(count.into()))
}

#[cfg(test)]
mod tests;
